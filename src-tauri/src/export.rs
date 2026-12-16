use crate::db::now_local_iso;
use crate::i18n::{tr, Key, Lang};
use crate::models::{
    AppError, ErrorCode, ExportResult, OperationKind, ReportDateRange, StockFilter,
};
use crate::queries::list_stock;
use crate::report::{get_report_with_today, operations_in_range};
use chrono::{Local, NaiveDate};
use rusqlite::Connection;
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use std::path::Path;

fn date_display(value: &str) -> String {
    value
        .get(0..10)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .map(|d| d.format("%d.%m.%Y").to_string())
        .unwrap_or_else(|| value.to_string())
}

fn time_display(value: &str) -> String {
    value.get(11..16).unwrap_or("").to_string()
}

fn set_widths(worksheet: &mut rust_xlsxwriter::Worksheet, widths: &[f64]) {
    for (index, width) in widths.iter().enumerate() {
        let _ = worksheet.set_column_width(index as u16, *width);
    }
}

fn period_label(range: &ReportDateRange) -> String {
    match range {
        ReportDateRange::AllTime => tr(Lang::Az, Key::PeriodAllTime).to_string(),
        ReportDateRange::Today => tr(Lang::Az, Key::PeriodToday).to_string(),
        ReportDateRange::Last7Days => tr(Lang::Az, Key::PeriodLast7).to_string(),
        ReportDateRange::Last30Days => tr(Lang::Az, Key::PeriodLast30).to_string(),
        ReportDateRange::Custom { from_date, to_date } => format!(
            "{}: {} - {}",
            tr(Lang::Az, Key::PeriodCustom),
            date_display(from_date),
            date_display(to_date)
        ),
    }
}

pub fn map_export_error(err: XlsxError, lang: Lang) -> AppError {
    match err {
        XlsxError::IoError(io) => map_io_error(&io, lang),
        _ => AppError::of(ErrorCode::IoError, lang),
    }
}

pub fn map_io_error(err: &std::io::Error, lang: Lang) -> AppError {
    if err.raw_os_error() == Some(32) || err.kind() == std::io::ErrorKind::PermissionDenied {
        AppError::of(ErrorCode::FileBusy, lang)
    } else {
        AppError::of(ErrorCode::IoError, lang)
    }
}

pub fn export_excel(
    conn: &Connection,
    range: &ReportDateRange,
    file_path: &str,
    lang: Lang,
) -> Result<ExportResult, AppError> {
    export_excel_with_today(conn, range, file_path, lang, Local::now().date_naive())
}

pub fn export_excel_with_today(
    conn: &Connection,
    range: &ReportDateRange,
    file_path: &str,
    lang: Lang,
    today: NaiveDate,
) -> Result<ExportResult, AppError> {
    let report = get_report_with_today(conn, range, lang, today)?;
    let ops = operations_in_range(conn, range, lang, today)?;
    let stock = list_stock(conn, &StockFilter::default(), Path::new(""), Lang::Az)?;

    let mut workbook = Workbook::new();
    let bold = Format::new().set_bold();
    let az = Lang::Az;
    let status_in_stock = tr(az, Key::StatusInStock);
    let status_low = tr(az, Key::StatusLow);
    let status_out = tr(az, Key::StatusOut);
    let type_inflow = tr(az, Key::TypeInflow);
    let type_outflow = tr(az, Key::TypeOutflow);
    let em_dash = "—";

    // Sheet 1: Anbar
    let stock_sheet = workbook.add_worksheet();
    stock_sheet
        .set_name("Anbar")
        .map_err(|err| map_export_error(err, lang))?;
    let stock_headers = [
        "№",
        "Məhsul",
        "Kateqoriya",
        "Qalıq",
        "Status",
        "Əlavə tarixi",
    ];
    for (col, header) in stock_headers.iter().enumerate() {
        stock_sheet
            .write_string_with_format(0, col as u16, *header, &bold)
            .map_err(|err| map_export_error(err, lang))?;
    }
    for (index, item) in stock.items.iter().enumerate() {
        let row = (index + 1) as u32;
        let status = match item.status {
            crate::models::StockStatus::InStock => status_in_stock,
            crate::models::StockStatus::Low => status_low,
            crate::models::StockStatus::Out => status_out,
        };
        stock_sheet
            .write_number(row, 0, (index + 1) as f64)
            .map_err(|err| map_export_error(err, lang))?;
        stock_sheet
            .write_string(row, 1, &item.name)
            .map_err(|err| map_export_error(err, lang))?;
        stock_sheet
            .write_string(row, 2, &item.category_name)
            .map_err(|err| map_export_error(err, lang))?;
        stock_sheet
            .write_number(row, 3, item.current_balance as f64)
            .map_err(|err| map_export_error(err, lang))?;
        stock_sheet
            .write_string(row, 4, status)
            .map_err(|err| map_export_error(err, lang))?;
        stock_sheet
            .write_string(row, 5, date_display(&item.created_at))
            .map_err(|err| map_export_error(err, lang))?;
    }
    let item_rows = stock.items.len() as i64;
    let stock_total_row = (item_rows + 1) as u32;
    stock_sheet
        .write_string(stock_total_row, 1, "Cəmi")
        .map_err(|err| map_export_error(err, lang))?;
    if item_rows > 0 {
        let formula = format!("=SUM(D2:D{})", stock_total_row);
        stock_sheet
            .write_formula(stock_total_row, 3, formula.as_str())
            .map_err(|err| map_export_error(err, lang))?;
    } else {
        stock_sheet
            .write_number(stock_total_row, 3, 0.0)
            .map_err(|err| map_export_error(err, lang))?;
    }
    set_widths(stock_sheet, &[6.0, 32.0, 20.0, 12.0, 18.0, 16.0]);

    // Sheet 2: Əməliyyatlar
    let ops_sheet = workbook.add_worksheet();
    ops_sheet
        .set_name("Əməliyyatlar")
        .map_err(|err| map_export_error(err, lang))?;
    let op_headers = [
        "№",
        "Tarix",
        "Vaxt",
        "Növ",
        "Məhsul",
        "Kateqoriya",
        "Təchizatçı",
        "Təchizatçı telefonu",
        "Miqdar",
        "Təhvil alan",
        "Vəzifə",
        "Telefon",
        "Qeyd",
    ];
    for (col, header) in op_headers.iter().enumerate() {
        ops_sheet
            .write_string_with_format(0, col as u16, *header, &bold)
            .map_err(|err| map_export_error(err, lang))?;
    }
    let mut sorted_ops = ops;
    sorted_ops.sort_by(|a, b| {
        a.occurred_at
            .cmp(&b.occurred_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    let mut op_rows = 0i64;
    for op in &sorted_ops {
        let kind_label = match op.kind {
            OperationKind::Inflow => type_inflow,
            OperationKind::Outflow => type_outflow,
        };
        let recipient = op.recipient_name.as_deref().unwrap_or(em_dash);
        let recipient_position = op.recipient_position.as_deref().unwrap_or(em_dash);
        let recipient_phone = op.recipient_phone.as_deref().unwrap_or(em_dash);
        let note = op.note.as_deref().unwrap_or(em_dash);
        for line in &op.lines {
            op_rows += 1;
            let row = op_rows as u32;
            let signed_qty = match op.kind {
                OperationKind::Inflow => line.quantity,
                OperationKind::Outflow => -line.quantity,
            };
            let supplier = line.supplier_name.as_deref().unwrap_or(em_dash);
            let supplier_phone = line.supplier_phone.as_deref().unwrap_or(em_dash);
            ops_sheet
                .write_number(row, 0, op_rows as f64)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 1, date_display(&op.occurred_at))
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 2, time_display(&op.occurred_at))
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 3, kind_label)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 4, &line.item_name)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 5, &line.category_name)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 6, supplier)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 7, supplier_phone)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_number(row, 8, signed_qty as f64)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 9, recipient)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 10, recipient_position)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 11, recipient_phone)
                .map_err(|err| map_export_error(err, lang))?;
            ops_sheet
                .write_string(row, 12, note)
                .map_err(|err| map_export_error(err, lang))?;
        }
    }
    let ops_total_row = (op_rows + 1) as u32;
    ops_sheet
        .write_string(ops_total_row, 7, "Cəmi")
        .map_err(|err| map_export_error(err, lang))?;
    if op_rows > 0 {
        let formula = format!("=SUM(I2:I{})", ops_total_row);
        ops_sheet
            .write_formula(ops_total_row, 8, formula.as_str())
            .map_err(|err| map_export_error(err, lang))?;
    } else {
        ops_sheet
            .write_number(ops_total_row, 8, 0.0)
            .map_err(|err| map_export_error(err, lang))?;
    }
    set_widths(
        ops_sheet,
        &[
            6.0, 14.0, 10.0, 14.0, 28.0, 18.0, 22.0, 24.0, 12.0, 22.0, 18.0, 20.0, 30.0,
        ],
    );

    // Sheet 3: Xülasə
    let summary_sheet = workbook.add_worksheet();
    summary_sheet
        .set_name("Xülasə")
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string_with_format(0, 0, "Dövr", &bold)
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string(0, 1, period_label(range))
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string_with_format(1, 0, "Yaradıldı", &bold)
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string(1, 1, now_local_iso())
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string_with_format(3, 0, "Göstərici", &bold)
        .map_err(|err| map_export_error(err, lang))?;
    summary_sheet
        .write_string_with_format(3, 1, "Dəyər", &bold)
        .map_err(|err| map_export_error(err, lang))?;
    let kpi_rows = [
        (tr(az, Key::StockOnHandLabel), report.kpi.stock_on_hand),
        (tr(az, Key::ReceivedLabel), report.kpi.received_units),
        (tr(az, Key::IssuedLabel), report.kpi.issued_units),
        (tr(az, Key::OperationsLabel), report.kpi.operation_count),
        (tr(az, Key::RecipientsLabel), report.kpi.unique_recipients),
        (tr(az, Key::OutOfStockLabel), report.kpi.out_of_stock_items),
    ];
    for (index, (label, value)) in kpi_rows.iter().enumerate() {
        let row = (4 + index) as u32;
        summary_sheet
            .write_string(row, 0, *label)
            .map_err(|err| map_export_error(err, lang))?;
        summary_sheet
            .write_number(row, 1, *value as f64)
            .map_err(|err| map_export_error(err, lang))?;
    }
    set_widths(summary_sheet, &[34.0, 32.0]);

    let path = Path::new(file_path);
    workbook
        .save(path)
        .map_err(|err| map_export_error(err, lang))?;
    Ok(ExportResult {
        file_path: file_path.to_string(),
        item_rows,
        operation_rows: op_rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::models::{CreateItemInput, IssueInput, IssueLineInput};
    use crate::queries::{create_item, issue_items};
    use crate::test_util::temp_test_dir;
    use std::fs;
    use std::io::Read;
    use zip::ZipArchive;

    fn seed(conn: &mut Connection) {
        create_item(
            conn,
            CreateItemInput {
                name: "A5 Journal".into(),
                category_name: "Journals".into(),
                initial_quantity: 4,
                image_source_path: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("0501234567".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        let zero = create_item(
            conn,
            CreateItemInput {
                name: "Flyer".into(),
                category_name: "Flyers".into(),
                initial_quantity: 0,
                image_source_path: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        let _ = zero;
    }

    fn workbook_xml(path: &Path) -> String {
        let file = fs::File::open(path).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        let mut all = String::new();
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).unwrap();
            let name = entry.name().map(|n| n.to_string()).unwrap_or_default();
            if name.ends_with(".xml") {
                let mut content = String::new();
                entry.read_to_string(&mut content).unwrap();
                all.push_str(&content);
                all.push('\n');
            }
        }
        all
    }

    #[test]
    fn export_creates_three_sheets_rows_statuses_and_sum_formulas() {
        let dir = temp_test_dir("export-sheets");
        let mut conn = open_memory();
        seed(&mut conn);
        let file = dir.join("report.xlsx");
        let result = export_excel_with_today(
            &conn,
            &ReportDateRange::AllTime,
            &file.to_string_lossy(),
            Lang::Ru,
            Local::now().date_naive(),
        )
        .unwrap();
        assert_eq!(result.item_rows, 2);
        assert_eq!(result.operation_rows, 1);
        let xml = workbook_xml(&file);
        for name in ["Anbar", "Əməliyyatlar", "Xülasə"] {
            assert!(xml.contains(name), "missing sheet {name}");
        }
        for header in [
            "Məhsul",
            "Kateqoriya",
            "Qalıq",
            "Status",
            "Əlavə tarixi",
            "Tarix",
            "Vaxt",
            "Növ",
            "Məhsul",
            "Təchizatçı",
            "Təchizatçı telefonu",
            "Miqdar",
            "Təhvil alan",
            "Vəzifə",
            "Telefon",
            "Qeyd",
        ] {
            assert!(xml.contains(header), "missing header {header}");
        }
        assert!(xml.contains("PaperCo"));
        assert!(xml.contains("+994 50 123 45 67"));
        assert!(xml.contains("Azalır"));
        assert!(xml.contains("Stokda yoxdur"));
        assert!(xml.contains("Mədaxil"));
        assert!(xml.contains("SUM(D2:D3)"));
        assert!(xml.contains("SUM(I2:I2)"));
        assert!(xml.contains("Anbar qalığı"));
        assert!(!xml.contains("Остаток"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn export_flattens_bulk_lines_with_signed_quantity_and_dash_recipient() {
        let dir = temp_test_dir("export-bulk");
        let mut conn = open_memory();
        let a = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 10,
                image_source_path: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        let b = create_item(
            &mut conn,
            CreateItemInput {
                name: "Poster".into(),
                category_name: "Posters".into(),
                initial_quantity: 10,
                image_source_path: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        issue_items(
            &mut conn,
            IssueInput {
                lines: vec![
                    IssueLineInput {
                        item_id: a.id,
                        quantity: 2,
                    },
                    IssueLineInput {
                        item_id: b.id,
                        quantity: 3,
                    },
                ],
                recipient_name: "Marketing".into(),
                occurred_at: "2025-01-15T10:30:00".into(),
                note: Some("event".into()),
                recipient_position: Some("Manager".into()),
                recipient_phone: Some("0559876543".into()),
            },
            Lang::En,
        )
        .unwrap();
        let file = dir.join("bulk.xlsx");
        let result = export_excel_with_today(
            &conn,
            &ReportDateRange::AllTime,
            &file.to_string_lossy(),
            Lang::En,
            Local::now().date_naive(),
        )
        .unwrap();
        // 2 initial inflows + 2 flattened outflow lines.
        assert_eq!(result.operation_rows, 4);
        let xml = workbook_xml(&file);
        assert!(xml.contains("—"));
        assert!(xml.contains("Məxaric"));
        assert!(xml.contains("Mədaxil"));
        assert!(xml.contains("Marketing"));
        assert!(xml.contains("Manager"));
        assert!(xml.contains("+994 55 987 65 43"));
        assert!(xml.contains("event"));
        assert!(xml.contains("SUM(I2:I5)"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn export_empty_database_is_valid_with_headers_and_zero_totals() {
        let dir = temp_test_dir("export-empty");
        let conn = open_memory();
        let file = dir.join("empty.xlsx");
        let result = export_excel_with_today(
            &conn,
            &ReportDateRange::AllTime,
            &file.to_string_lossy(),
            Lang::En,
            Local::now().date_naive(),
        )
        .unwrap();
        assert_eq!(result.item_rows, 0);
        assert_eq!(result.operation_rows, 0);
        assert!(file.exists());
        let xml = workbook_xml(&file);
        assert!(xml.contains("Anbar"));
        assert!(xml.contains("Əməliyyatlar"));
        assert!(xml.contains("Xülasə"));
    }

    #[test]
    fn export_error_mapping_and_invalid_path() {
        let err32 = std::io::Error::from_raw_os_error(32);
        let busy = map_io_error(&err32, Lang::En);
        assert_eq!(busy.code, "file_busy");
        let perm = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied");
        assert_eq!(map_io_error(&perm, Lang::En).code, "file_busy");
        let other = std::io::Error::new(std::io::ErrorKind::NotFound, "missing");
        assert_eq!(map_io_error(&other, Lang::En).code, "io_error");

        let conn = open_memory();
        let dir = temp_test_dir("export-errors");
        let missing_parent = dir.join("missing-dir").join("report.xlsx");
        let result = export_excel_with_today(
            &conn,
            &ReportDateRange::AllTime,
            &missing_parent.to_string_lossy(),
            Lang::En,
            Local::now().date_naive(),
        );
        assert!(result.is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
