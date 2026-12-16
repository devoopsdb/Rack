use crate::i18n::{month_name, weekday_labels, Key, Lang};
use crate::models::{
    ActivityPoint, AppError, DynamicsGranularity, DynamicsPoint, ErrorCode, OperationKind,
    OperationRecord, ReportDateRange, ReportKpi, ReportPayload, StockByCategory, TopItem,
    TopRecipient,
};
use crate::queries::{load_all_operations, validate_filter_date};
use crate::text::az_compare;
use chrono::{Datelike, Local, NaiveDate};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DateBounds {
    pub(crate) from: Option<NaiveDate>,
    pub(crate) to: Option<NaiveDate>,
}

pub(crate) fn resolve_bounds(
    range: &ReportDateRange,
    today: NaiveDate,
    lang: Lang,
) -> Result<DateBounds, AppError> {
    match range {
        ReportDateRange::AllTime => Ok(DateBounds {
            from: None,
            to: None,
        }),
        ReportDateRange::Today => Ok(DateBounds {
            from: Some(today),
            to: Some(today),
        }),
        ReportDateRange::Last7Days => Ok(DateBounds {
            from: Some(today - chrono::Duration::days(6)),
            to: Some(today),
        }),
        ReportDateRange::Last30Days => Ok(DateBounds {
            from: Some(today - chrono::Duration::days(29)),
            to: Some(today),
        }),
        ReportDateRange::Custom { from_date, to_date } => {
            let from = validate_filter_date(from_date, lang)?;
            let to = validate_filter_date(to_date, lang)?;
            if from > to {
                return Err(AppError::validation_key(lang, Key::InvalidDateRange));
            }
            Ok(DateBounds {
                from: Some(from),
                to: Some(to),
            })
        }
    }
}

fn operations_in_bounds(
    conn: &Connection,
    range: &ReportDateRange,
    lang: Lang,
    today: NaiveDate,
) -> Result<(Vec<OperationRecord>, DateBounds), AppError> {
    let bounds = resolve_bounds(range, today, lang)?;
    let from_bound = bounds.from.map(|d| format!("{d}T00:00:00"));
    let to_bound = bounds.to.map(|d| format!("{d}T23:59:59"));
    let all = load_all_operations(conn, lang)?;
    let filtered = all
        .into_iter()
        .filter(|op| {
            if let Some(bound) = from_bound.as_deref() {
                if op.occurred_at.as_str() < bound {
                    return false;
                }
            }
            if let Some(bound) = to_bound.as_deref() {
                if op.occurred_at.as_str() > bound {
                    return false;
                }
            }
            true
        })
        .collect();
    Ok((filtered, bounds))
}

pub(crate) fn operations_in_range(
    conn: &Connection,
    range: &ReportDateRange,
    lang: Lang,
    today: NaiveDate,
) -> Result<Vec<OperationRecord>, AppError> {
    Ok(operations_in_bounds(conn, range, lang, today)?.0)
}

fn occurred_date(op: &OperationRecord) -> Option<NaiveDate> {
    op.occurred_at
        .get(0..10)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

fn occurred_hour(op: &OperationRecord) -> Option<usize> {
    op.occurred_at
        .get(11..13)
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|h| *h < 24)
}

pub fn get_report(
    conn: &Connection,
    range: &ReportDateRange,
    lang: Lang,
) -> Result<ReportPayload, AppError> {
    get_report_with_today(conn, range, lang, Local::now().date_naive())
}

pub fn get_report_with_today(
    conn: &Connection,
    range: &ReportDateRange,
    lang: Lang,
    today: NaiveDate,
) -> Result<ReportPayload, AppError> {
    let (period_ops, bounds) = operations_in_bounds(conn, range, lang, today)?;

    let stock_on_hand: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(current_balance), 0) FROM items",
            [],
            |row| row.get(0),
        )
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    let out_of_stock_items: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM items WHERE current_balance = 0",
            [],
            |row| row.get(0),
        )
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;

    let mut received_units = 0i64;
    let mut issued_units = 0i64;
    let mut unique_recipients: HashSet<String> = HashSet::new();
    let mut issued_groups: HashMap<(String, String), (i64, HashSet<i64>)> = HashMap::new();
    let mut received_groups: HashMap<(String, String), (i64, HashSet<i64>)> = HashMap::new();
    let mut recipient_groups: HashMap<String, (i64, HashSet<i64>)> = HashMap::new();

    for op in &period_ops {
        let line_total: i64 = op.lines.iter().map(|line| line.quantity).sum();
        match op.kind {
            OperationKind::Inflow => {
                received_units += line_total;
                for line in &op.lines {
                    let entry = received_groups
                        .entry((line.item_name.clone(), line.category_name.clone()))
                        .or_default();
                    entry.0 += line.quantity;
                    entry.1.insert(op.id);
                }
            }
            OperationKind::Outflow => {
                issued_units += line_total;
                if let Some(recipient) = &op.recipient_name {
                    unique_recipients.insert(recipient.clone());
                    let entry = recipient_groups.entry(recipient.clone()).or_default();
                    entry.0 += line_total;
                    entry.1.insert(op.id);
                }
                for line in &op.lines {
                    let entry = issued_groups
                        .entry((line.item_name.clone(), line.category_name.clone()))
                        .or_default();
                    entry.0 += line.quantity;
                    entry.1.insert(op.id);
                }
            }
        }
    }

    let kpi = ReportKpi {
        stock_on_hand,
        received_units,
        issued_units,
        operation_count: period_ops.len() as i64,
        unique_recipients: unique_recipients.len() as i64,
        out_of_stock_items,
    };

    let make_top_items = |groups: HashMap<(String, String), (i64, HashSet<i64>)>| -> Vec<TopItem> {
        let mut list: Vec<TopItem> = groups
            .into_iter()
            .map(|((name, category_name), (units, ops))| TopItem {
                name,
                category_name,
                units,
                operation_count: ops.len() as i64,
            })
            .collect();
        list.sort_by(|a, b| {
            b.units
                .cmp(&a.units)
                .then_with(|| b.operation_count.cmp(&a.operation_count))
                .then_with(|| az_compare(&a.name, &b.name))
                .then_with(|| az_compare(&a.category_name, &b.category_name))
        });
        list
    };
    let top_issued = make_top_items(issued_groups);
    let top_received = make_top_items(received_groups);

    let mut top_recipients: Vec<TopRecipient> = recipient_groups
        .into_iter()
        .map(|(name, (units, ops))| TopRecipient {
            name,
            units,
            operation_count: ops.len() as i64,
        })
        .collect();
    top_recipients.sort_by(|a, b| {
        b.units
            .cmp(&a.units)
            .then_with(|| b.operation_count.cmp(&a.operation_count))
            .then_with(|| az_compare(&a.name, &b.name))
    });

    let mut category_groups: HashMap<String, (i64, i64)> = HashMap::new();
    {
        let mut stmt = conn
            .prepare(
                "SELECT c.name, i.current_balance FROM items i JOIN categories c ON c.id = i.category_id",
            )
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            })
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        for row in rows {
            let (name, balance) = row.map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            let entry = category_groups.entry(name).or_default();
            entry.0 += balance;
            entry.1 += 1;
        }
    }
    let mut stock_by_category: Vec<StockByCategory> = category_groups
        .into_iter()
        .map(|(name, (units, item_count))| StockByCategory {
            name,
            units,
            item_count,
        })
        .collect();
    stock_by_category.sort_by(|a, b| {
        b.units
            .cmp(&a.units)
            .then_with(|| az_compare(&a.name, &b.name))
    });

    // Dynamics.
    let dynamics_span: Option<(NaiveDate, NaiveDate)> = match (bounds.from, bounds.to) {
        (Some(from), Some(to)) => Some((from, to)),
        _ => {
            if period_ops.is_empty() {
                None
            } else {
                let mut min_date: Option<NaiveDate> = None;
                let mut max_date: Option<NaiveDate> = None;
                for op in &period_ops {
                    if let Some(date) = occurred_date(op) {
                        min_date = Some(min_date.map_or(date, |current| current.min(date)));
                        max_date = Some(max_date.map_or(date, |current| current.max(date)));
                    }
                }
                match (min_date, max_date) {
                    (Some(min), Some(max)) => Some((min, max)),
                    _ => None,
                }
            }
        }
    };
    let (dynamics_granularity, dynamics) = match dynamics_span {
        None => (DynamicsGranularity::Day, Vec::new()),
        Some((start, end)) => {
            let span_days = (end - start).num_days() + 1;
            let granularity = if span_days <= 31 {
                DynamicsGranularity::Day
            } else {
                DynamicsGranularity::Month
            };
            let mut accum: HashMap<String, (i64, i64)> = HashMap::new();
            for op in &period_ops {
                let Some(date) = occurred_date(op) else {
                    continue;
                };
                let key = match granularity {
                    DynamicsGranularity::Day => date.format("%Y-%m-%d").to_string(),
                    DynamicsGranularity::Month => date.format("%Y-%m").to_string(),
                };
                let entry = accum.entry(key).or_default();
                match op.kind {
                    OperationKind::Inflow => entry.0 += op.total_quantity,
                    OperationKind::Outflow => entry.1 += op.total_quantity,
                }
            }
            let mut points = Vec::new();
            match granularity {
                DynamicsGranularity::Day => {
                    let mut current = start;
                    while current <= end {
                        let key = current.format("%Y-%m-%d").to_string();
                        let label = current.format("%d.%m").to_string();
                        let (received, issued) = accum.get(&key).copied().unwrap_or((0, 0));
                        points.push(DynamicsPoint {
                            key,
                            label,
                            received_units: received,
                            issued_units: issued,
                        });
                        match current.succ_opt() {
                            Some(next) => current = next,
                            None => break,
                        }
                    }
                }
                DynamicsGranularity::Month => {
                    let mut year = start.year();
                    let mut month = start.month();
                    let end_year = end.year();
                    let end_month = end.month();
                    while year < end_year || (year == end_year && month <= end_month) {
                        let key = format!("{year:04}-{month:02}");
                        let label = format!("{} {}", month_name(lang, month), year);
                        let (received, issued) = accum.get(&key).copied().unwrap_or((0, 0));
                        points.push(DynamicsPoint {
                            key,
                            label,
                            received_units: received,
                            issued_units: issued,
                        });
                        if month == 12 {
                            year += 1;
                            month = 1;
                        } else {
                            month += 1;
                        }
                    }
                }
            }
            (granularity, points)
        }
    };

    let weekday_names = weekday_labels(lang);
    let mut weekday_units = [0i64; 7];
    let mut hour_units = [0i64; 24];
    for op in &period_ops {
        if op.kind != OperationKind::Outflow {
            continue;
        }
        let total: i64 = op.lines.iter().map(|line| line.quantity).sum();
        if let Some(date) = occurred_date(op) {
            let index = date.weekday().num_days_from_monday() as usize;
            weekday_units[index] += total;
        }
        if let Some(hour) = occurred_hour(op) {
            hour_units[hour] += total;
        }
    }
    let weekday_activity = weekday_names
        .iter()
        .zip(weekday_units)
        .map(|(label, units)| ActivityPoint {
            label: (*label).to_string(),
            units,
        })
        .collect();
    let hour_activity = hour_units
        .iter()
        .enumerate()
        .map(|(hour, units)| ActivityPoint {
            label: format!("{hour:02}"),
            units: *units,
        })
        .collect();

    Ok(ReportPayload {
        kpi,
        top_issued,
        top_received,
        top_recipients,
        stock_by_category,
        dynamics_granularity,
        dynamics,
        weekday_activity,
        hour_activity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::models::{CreateItemInput, IssueInput, IssueLineInput, ReplenishInput};
    use crate::queries::{create_item, delete_item, issue_items, replenish_item};
    use std::path::Path;

    fn item(conn: &mut Connection, name: &str, category: &str, qty: i64) -> i64 {
        create_item(
            conn,
            CreateItemInput {
                name: name.into(),
                category_name: category.into(),
                initial_quantity: qty,
                image_source_path: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap()
        .id
    }

    fn issue(conn: &mut Connection, item_id: i64, qty: i64, recipient: &str, at: &str) {
        issue_items(
            conn,
            IssueInput {
                lines: vec![IssueLineInput {
                    item_id,
                    quantity: qty,
                }],
                recipient_name: recipient.into(),
                occurred_at: at.into(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
    }

    #[test]
    fn report_bounds_and_validation() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 16).unwrap();
        let all = resolve_bounds(&ReportDateRange::AllTime, today, Lang::En).unwrap();
        assert_eq!(all.from, None);
        let today_bound = resolve_bounds(&ReportDateRange::Today, today, Lang::En).unwrap();
        assert_eq!(today_bound.from, Some(today));
        assert_eq!(today_bound.to, Some(today));
        let week = resolve_bounds(&ReportDateRange::Last7Days, today, Lang::En).unwrap();
        assert_eq!(
            week.from,
            Some(NaiveDate::from_ymd_opt(2026, 12, 10).unwrap())
        );
        let month = resolve_bounds(&ReportDateRange::Last30Days, today, Lang::En).unwrap();
        assert_eq!(
            month.from,
            Some(NaiveDate::from_ymd_opt(2026, 11, 17).unwrap())
        );

        let custom = ReportDateRange::Custom {
            from_date: "2026-12-01".into(),
            to_date: "2026-12-16".into(),
        };
        assert!(resolve_bounds(&custom, today, Lang::En).is_ok());
        let invalid_date = ReportDateRange::Custom {
            from_date: "2026-02-30".into(),
            to_date: "2026-03-01".into(),
        };
        assert_eq!(
            resolve_bounds(&invalid_date, today, Lang::En)
                .unwrap_err()
                .code,
            "validation"
        );
        let inverted = ReportDateRange::Custom {
            from_date: "2026-12-17".into(),
            to_date: "2026-12-16".into(),
        };
        assert_eq!(
            resolve_bounds(&inverted, today, Lang::En).unwrap_err().code,
            "validation"
        );
    }

    #[test]
    fn report_kpis_top_lists_and_stock_snapshot() {
        let mut conn = open_memory();
        let now = Local::now();
        let today = now.date_naive();
        let today_at = |offset_secs: i64| {
            (now - chrono::Duration::seconds(offset_secs))
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string()
        };
        let yesterday_at = (now - chrono::Duration::days(1))
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string();
        let a = item(&mut conn, "A5 Journal", "Journals", 10);
        let b = item(&mut conn, "Brochure", "Flyers", 0);
        let _ = item(&mut conn, "Poster", "Posters", 0);
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: b,
                quantity: 5,
                occurred_at: today_at(2),
                note: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        issue(&mut conn, a, 3, "Marketing", &today_at(1));
        issue(&mut conn, b, 2, "Sales", &yesterday_at);

        let today_report =
            get_report_with_today(&conn, &ReportDateRange::Today, Lang::En, today).unwrap();
        assert_eq!(today_report.kpi.received_units, 15);
        assert_eq!(today_report.kpi.issued_units, 3);
        assert_eq!(today_report.kpi.operation_count, 3);
        assert_eq!(today_report.kpi.unique_recipients, 1);
        assert_eq!(today_report.kpi.stock_on_hand, 10);
        assert_eq!(today_report.kpi.out_of_stock_items, 1);
        assert_eq!(today_report.top_issued.len(), 1);
        assert_eq!(today_report.top_issued[0].name, "A5 Journal");
        assert_eq!(today_report.top_issued[0].units, 3);
        assert_eq!(today_report.top_recipients[0].name, "Marketing");
        assert_eq!(today_report.top_received.len(), 2);
        assert_eq!(today_report.top_received[0].name, "A5 Journal");
        assert_eq!(today_report.top_received[0].units, 10);

        let all_report =
            get_report_with_today(&conn, &ReportDateRange::AllTime, Lang::En, today).unwrap();
        assert_eq!(all_report.kpi.received_units, 15);
        assert_eq!(all_report.kpi.issued_units, 5);
        assert_eq!(all_report.kpi.operation_count, 4);
        assert_eq!(all_report.kpi.unique_recipients, 2);
        assert_eq!(all_report.kpi.stock_on_hand, 10);
        assert_eq!(all_report.kpi.out_of_stock_items, 1);
        let stock_categories: Vec<(String, i64, i64)> = all_report
            .stock_by_category
            .iter()
            .map(|row| (row.name.clone(), row.units, row.item_count))
            .collect();
        assert_eq!(stock_categories.len(), 3);
        assert_eq!(stock_categories[0].0, "Journals");
        assert_eq!(stock_categories[0].1, 7);
        assert_eq!(stock_categories[1].1, 3);
        assert_eq!(stock_categories[2].1, 0);
    }

    #[test]
    fn report_rankings_are_untruncated_and_count_deleted_snapshots() {
        let mut conn = open_memory();
        let today = Local::now().date_naive();
        let now_at = (Local::now() - chrono::Duration::seconds(1))
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string();
        let mut ids = Vec::new();
        for i in 0..12 {
            ids.push(item(&mut conn, &format!("Item {i:02}"), "Journals", 2));
        }
        for (index, id) in ids.iter().enumerate() {
            issue(&mut conn, *id, 1, &format!("Recipient {index:02}"), &now_at);
        }
        delete_item(&mut conn, ids[0], Path::new(""), Lang::En).unwrap();
        let report =
            get_report_with_today(&conn, &ReportDateRange::AllTime, Lang::En, today).unwrap();
        assert_eq!(report.top_issued.len(), 12);
        assert!(report
            .top_issued
            .iter()
            .any(|top| top.name == "Item 00" && top.units == 1));
        assert_eq!(report.top_received.len(), 12);
        assert_eq!(report.top_recipients.len(), 12);
    }

    #[test]
    fn report_dynamics_granularity_zero_fill_and_activity() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 0);
        let b = item(&mut conn, "Brochure", "Flyers", 0);
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: a,
                quantity: 10,
                occurred_at: "2025-02-01T10:00:00".into(),
                note: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: b,
                quantity: 5,
                occurred_at: "2025-02-02T11:00:00".into(),
                note: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        issue(&mut conn, a, 4, "Marketing", "2025-02-03T14:30:00");

        let range = ReportDateRange::Custom {
            from_date: "2025-02-01".into(),
            to_date: "2025-02-03".into(),
        };
        let report =
            get_report_with_today(&conn, &range, Lang::Ru, Local::now().date_naive()).unwrap();
        assert_eq!(report.dynamics_granularity, DynamicsGranularity::Day);
        assert_eq!(report.dynamics.len(), 3);
        assert_eq!(report.dynamics[0].key, "2025-02-01");
        assert_eq!(report.dynamics[0].label, "01.02");
        assert_eq!(report.dynamics[0].received_units, 10);
        assert_eq!(report.dynamics[1].received_units, 5);
        assert_eq!(report.dynamics[2].issued_units, 4);
        assert_eq!(report.weekday_activity.len(), 7);
        assert_eq!(
            report.weekday_activity.iter().map(|p| p.units).sum::<i64>(),
            4
        );
        assert_eq!(report.hour_activity.len(), 24);
        assert_eq!(report.hour_activity[14].units, 4);
        assert_eq!(report.hour_activity[14].label, "14");
        assert_eq!(report.kpi.issued_units, 4);

        let empty_bounded = ReportDateRange::Custom {
            from_date: "2025-03-01".into(),
            to_date: "2025-03-02".into(),
        };
        let empty_report =
            get_report_with_today(&conn, &empty_bounded, Lang::En, Local::now().date_naive())
                .unwrap();
        assert_eq!(empty_report.dynamics.len(), 2);
        assert!(empty_report
            .dynamics
            .iter()
            .all(|p| p.received_units == 0 && p.issued_units == 0));
        assert_eq!(empty_report.weekday_activity.len(), 7);
        assert_eq!(empty_report.hour_activity.len(), 24);

        let month_range = ReportDateRange::Custom {
            from_date: "2025-01-01".into(),
            to_date: "2025-02-28".into(),
        };
        let month_report =
            get_report_with_today(&conn, &month_range, Lang::En, Local::now().date_naive())
                .unwrap();
        assert_eq!(
            month_report.dynamics_granularity,
            DynamicsGranularity::Month
        );
        assert_eq!(month_report.dynamics.len(), 2);
        assert_eq!(month_report.dynamics[0].key, "2025-01");
        assert_eq!(month_report.dynamics[1].key, "2025-02");
        assert!(month_report.dynamics[1].label.contains("February"));
        assert_eq!(month_report.dynamics[1].received_units, 15);
        assert_eq!(month_report.dynamics[1].issued_units, 4);

        let mut fresh = open_memory();
        let _ = item(&mut fresh, "Empty", "Journals", 0);
        let empty_all = get_report_with_today(
            &fresh,
            &ReportDateRange::AllTime,
            Lang::En,
            Local::now().date_naive(),
        )
        .unwrap();
        assert!(empty_all.dynamics.is_empty());
        assert_eq!(empty_all.weekday_activity.len(), 7);
        assert_eq!(empty_all.hour_activity.len(), 24);
        assert!(empty_all.weekday_activity.iter().all(|p| p.units == 0));
        assert!(empty_all.hour_activity.iter().all(|p| p.units == 0));
    }

    #[test]
    fn report_ties_sort_by_az_name_and_deleted_recipient_snapshots_remain() {
        let mut conn = open_memory();
        let today = Local::now().date_naive();
        let at = (Local::now() - chrono::Duration::seconds(1))
            .format("%Y-%m-%dT%H:%M:%S")
            .to_string();
        let a = item(&mut conn, "Item A", "Journals", 5);
        let b = item(&mut conn, "Item B", "Journals", 5);
        issue(&mut conn, a, 1, "Beta", &at);
        issue(&mut conn, b, 1, "Alpha", &at);
        let report =
            get_report_with_today(&conn, &ReportDateRange::AllTime, Lang::En, today).unwrap();
        assert_eq!(report.top_issued[0].name, "Item A");
        assert_eq!(report.top_recipients[0].name, "Alpha");
        assert_eq!(report.top_recipients[1].name, "Beta");
    }
}
