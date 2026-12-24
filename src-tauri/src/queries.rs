use crate::db::now_local_iso;
use crate::dictionaries::{
    find_or_create_category, find_or_create_recipient, find_or_create_supplier,
};
use crate::i18n::{Key, Lang};
use crate::images;
use crate::models::{
    AppError, CreateItemInput, ErrorCode, IssueInput, OperationFilter, OperationKind,
    OperationLine, OperationListResponse, OperationRecord, ReplenishInput, StockFilter, StockItem,
    StockListResponse, StockSort, StockStatus, StockStatusFilter, StockSummary, UpdateItemInput,
};
use crate::text::{az_compare, normalize_display, normalize_key, validate_display_name};
use chrono::{Local, NaiveDate, NaiveDateTime};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const LOW_STOCK_THRESHOLD: i64 = 5;
const MAX_QUANTITY: i64 = 999_999;

pub fn status_for_balance(balance: i64) -> StockStatus {
    if balance <= 0 {
        StockStatus::Out
    } else if balance <= LOW_STOCK_THRESHOLD {
        StockStatus::Low
    } else {
        StockStatus::InStock
    }
}

fn db_err(lang: Lang) -> AppError {
    AppError::of(ErrorCode::DbError, lang)
}

fn image_path_for(images_dir: &Path, stored_name: Option<&str>) -> Option<String> {
    stored_name.map(|name| images_dir.join(name).to_string_lossy().to_string())
}

fn map_item_row(row: &rusqlite::Row<'_>, images_dir: &Path) -> rusqlite::Result<StockItem> {
    let stored_image: Option<String> = row.get(4)?;
    let balance: i64 = row.get(5)?;
    Ok(StockItem {
        id: row.get(0)?,
        name: row.get(1)?,
        category_id: row.get(2)?,
        category_name: row.get(3)?,
        image_file: image_path_for(images_dir, stored_image.as_deref()),
        current_balance: balance,
        status: status_for_balance(balance),
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
        last_supplier_name: row.get(8)?,
        last_supplier_phone: row.get(9)?,
    })
}

const STOCK_SELECT: &str = "SELECT i.id, i.name, i.category_id, c.name, i.image_file, i.current_balance, i.created_at, i.updated_at, s.name, s.contact_phone \
     FROM items i JOIN categories c ON c.id = i.category_id \
     LEFT JOIN suppliers s ON s.id = ( \
         SELECT ol.supplier_id FROM operation_lines ol JOIN operations o ON o.id = ol.operation_id \
         WHERE ol.item_id = i.id AND ol.supplier_id IS NOT NULL \
         ORDER BY o.occurred_at DESC, o.id DESC LIMIT 1 \
     )";

fn load_all_stock_items(
    conn: &Connection,
    images_dir: &Path,
    lang: Lang,
) -> Result<Vec<StockItem>, AppError> {
    let mut stmt = conn.prepare(STOCK_SELECT).map_err(|_| db_err(lang))?;
    let mapped = stmt
        .query_map([], |row| map_item_row(row, images_dir))
        .map_err(|_| db_err(lang))?;
    mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| db_err(lang))
}

fn fetch_item_by_id(
    conn: &Connection,
    id: i64,
    images_dir: &Path,
    lang: Lang,
) -> Result<StockItem, AppError> {
    let sql = format!("{STOCK_SELECT} WHERE i.id = ?1");
    let mut stmt = conn.prepare(&sql).map_err(|_| db_err(lang))?;
    stmt.query_row(params![id], |row| map_item_row(row, images_dir))
        .optional()
        .map_err(|_| db_err(lang))?
        .ok_or_else(|| AppError::of(ErrorCode::NotFound, lang))
}

pub fn list_stock(
    conn: &Connection,
    filter: &StockFilter,
    images_dir: &Path,
    lang: Lang,
) -> Result<StockListResponse, AppError> {
    let all = load_all_stock_items(conn, images_dir, lang)?;
    let summary = StockSummary {
        item_count: all.len() as i64,
        total_units: all.iter().map(|item| item.current_balance).sum(),
        low_stock_count: all
            .iter()
            .filter(|item| (1..=LOW_STOCK_THRESHOLD).contains(&item.current_balance))
            .count() as i64,
        out_of_stock_count: all.iter().filter(|item| item.current_balance == 0).count() as i64,
        low_stock_threshold: LOW_STOCK_THRESHOLD,
    };

    let search_key = filter
        .search
        .as_deref()
        .map(normalize_key)
        .filter(|key| !key.is_empty());
    let mut items: Vec<StockItem> = all
        .into_iter()
        .filter(|item| {
            if let Some(category_id) = filter.category_id {
                if item.category_id != category_id {
                    return false;
                }
            }
            let status_ok = match filter.status {
                StockStatusFilter::All => true,
                StockStatusFilter::InStock => item.current_balance > LOW_STOCK_THRESHOLD,
                StockStatusFilter::Low => (1..=LOW_STOCK_THRESHOLD).contains(&item.current_balance),
                StockStatusFilter::Out => item.current_balance == 0,
            };
            if !status_ok {
                return false;
            }
            if let Some(key) = search_key.as_deref() {
                let item_key = normalize_key(&item.name);
                let category_key = normalize_key(&item.category_name);
                if !item_key.contains(key) && !category_key.contains(key) {
                    return false;
                }
            }
            true
        })
        .collect();

    items.sort_by(|a, b| match filter.sort {
        StockSort::NameAsc => az_compare(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)),
        StockSort::NameDesc => az_compare(&b.name, &a.name).then_with(|| a.id.cmp(&b.id)),
        StockSort::StockDesc => b
            .current_balance
            .cmp(&a.current_balance)
            .then_with(|| az_compare(&a.name, &b.name))
            .then_with(|| a.id.cmp(&b.id)),
        StockSort::StockAsc => a
            .current_balance
            .cmp(&b.current_balance)
            .then_with(|| az_compare(&a.name, &b.name))
            .then_with(|| a.id.cmp(&b.id)),
        StockSort::Newest => b
            .created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id)),
        StockSort::Oldest => a
            .created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id)),
    });
    let total = items.len() as i64;
    Ok(StockListResponse {
        items,
        total,
        summary,
    })
}

pub fn create_item(
    conn: &mut Connection,
    input: CreateItemInput,
    images_dir: &Path,
    lang: Lang,
) -> Result<StockItem, AppError> {
    let name = validate_display_name(&input.name, 250, lang, Key::NameRequired)?;
    let category_display =
        validate_display_name(&input.category_name, 150, lang, Key::CategoryRequired)?;
    if !(0..=MAX_QUANTITY).contains(&input.initial_quantity) {
        return Err(AppError::validation_key(lang, Key::InvalidQuantity));
    }
    let supplier_input: Option<(String, Option<String>)> = if input.initial_quantity > 0 {
        let supplier_name = input
            .supplier_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        match supplier_name {
            Some(raw_name) => {
                let supplier_display =
                    validate_display_name(raw_name, 200, lang, Key::NameRequired)?;
                let phone = crate::text::validate_phone_opt(input.supplier_phone.as_deref(), lang)?;
                Some((supplier_display, phone))
            }
            None => {
                if input
                    .supplier_phone
                    .as_deref()
                    .map(|value| !value.trim().is_empty())
                    .unwrap_or(false)
                {
                    return Err(AppError::validation_key(lang, Key::PhoneRequiresSupplier));
                }
                None
            }
        }
    } else {
        None
    };
    let new_file = match input
        .image_source_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(source) => Some(images::save_item_image(
            Path::new(source),
            images_dir,
            lang,
        )?),
        None => None,
    };

    let result: Result<(i64, Option<String>), AppError> = (|| {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| db_err(lang))?;
        let name_key = normalize_key(&name);
        let existing: Option<(i64, String, Option<String>)> = tx
            .query_row(
                "SELECT id, name, image_file FROM items WHERE name_norm = ?1",
                params![name_key],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|_| db_err(lang))?;
        let (category_id, category_name) = find_or_create_category(&tx, &category_display, lang)?;
        let now = now_local_iso();
        let (item_id, item_name_snapshot, old_file_to_delete) = if let Some((
            existing_id,
            existing_name,
            existing_image,
        )) = existing
        {
            let final_image = match new_file.as_deref() {
                Some(file) => Some(file.to_string()),
                None => existing_image.clone(),
            };
            tx.execute(
                "UPDATE items SET category_id = ?1, image_file = ?2, current_balance = current_balance + ?3, updated_at = ?4 WHERE id = ?5",
                params![category_id, final_image, input.initial_quantity, now, existing_id],
            )
            .map_err(|_| db_err(lang))?;
            let old_to_delete = if new_file.is_some() {
                existing_image
            } else {
                None
            };
            (existing_id, existing_name, old_to_delete)
        } else {
            tx.execute(
                "INSERT INTO items (name, name_norm, category_id, image_file, current_balance, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![
                    name,
                    name_key,
                    category_id,
                    new_file.as_deref(),
                    input.initial_quantity,
                    now
                ],
            )
            .map_err(|_| db_err(lang))?;
            (tx.last_insert_rowid(), name.clone(), None)
        };
        if input.initial_quantity > 0 {
            let supplier_data = match supplier_input.as_ref() {
                Some((supplier_name, phone)) => {
                    let (supplier_id, display_name, resulting_phone) =
                        find_or_create_supplier(&tx, supplier_name, phone.as_deref(), lang)?;
                    Some((supplier_id, display_name, resulting_phone))
                }
                None => None,
            };
            tx.execute(
                "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot, note, created_at) \
                 VALUES ('inflow', ?1, NULL, NULL, NULL, ?2)",
                params![now, now],
            )
            .map_err(|_| db_err(lang))?;
            let operation_id = tx.last_insert_rowid();
            let (supplier_id, supplier_name, supplier_phone) = match supplier_data {
                Some((id, name, phone)) => (Some(id), Some(name), phone),
                None => (None, None, None),
            };
            tx.execute(
                "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, supplier_name_snapshot, supplier_phone_snapshot, quantity) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    operation_id,
                    item_id,
                    item_name_snapshot,
                    category_name,
                    supplier_id,
                    supplier_name,
                    supplier_phone,
                    input.initial_quantity
                ],
            )
            .map_err(|_| db_err(lang))?;
        }
        tx.commit().map_err(|_| db_err(lang))?;
        Ok((item_id, old_file_to_delete))
    })();

    match result {
        Ok((item_id, old_file_to_delete)) => {
            if let Some(file) = old_file_to_delete.as_deref() {
                images::remove_image_file(images_dir, file);
            }
            fetch_item_by_id(conn, item_id, images_dir, lang)
        }
        Err(err) => {
            if let Some(file) = new_file.as_deref() {
                images::remove_image_file(images_dir, file);
            }
            Err(err)
        }
    }
}

pub fn update_item(
    conn: &mut Connection,
    id: i64,
    input: UpdateItemInput,
    images_dir: &Path,
    lang: Lang,
) -> Result<StockItem, AppError> {
    let name = validate_display_name(&input.name, 250, lang, Key::NameRequired)?;
    let category_display =
        validate_display_name(&input.category_name, 150, lang, Key::CategoryRequired)?;
    if !(0..=MAX_QUANTITY).contains(&input.current_balance) {
        return Err(AppError::validation_key(lang, Key::InvalidQuantity));
    }
    let old_file: Option<String> = conn
        .query_row(
            "SELECT image_file FROM items WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| db_err(lang))?
        .ok_or_else(|| AppError::of(ErrorCode::NotFound, lang))?;

    let new_file = match input
        .image_source_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(source) => Some(images::save_item_image(
            Path::new(source),
            images_dir,
            lang,
        )?),
        None if input.remove_image => None,
        None => old_file.clone(),
    };

    let result: Result<(), AppError> = (|| {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| db_err(lang))?;
        let name_key = normalize_key(&name);
        let duplicate: Option<i64> = tx
            .query_row(
                "SELECT id FROM items WHERE name_norm = ?1 AND id <> ?2",
                params![name_key, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| db_err(lang))?;
        if duplicate.is_some() {
            return Err(AppError::of(ErrorCode::Duplicate, lang));
        }
        let (category_id, _) = find_or_create_category(&tx, &category_display, lang)?;
        let now = now_local_iso();
        let updated = tx
            .execute(
                "UPDATE items SET name = ?1, name_norm = ?2, category_id = ?3, image_file = ?4, current_balance = ?5, updated_at = ?6 WHERE id = ?7",
                params![
                    name,
                    name_key,
                    category_id,
                    new_file.as_deref(),
                    input.current_balance,
                    now,
                    id
                ],
            )
            .map_err(|err| {
                if err.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
                    AppError::of(ErrorCode::Duplicate, lang)
                } else {
                    db_err(lang)
                }
            })?;
        if updated == 0 {
            return Err(AppError::of(ErrorCode::NotFound, lang));
        }
        tx.commit().map_err(|_| db_err(lang))?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            if old_file != new_file {
                if let Some(old) = old_file.as_deref() {
                    images::remove_image_file(images_dir, old);
                }
            }
            fetch_item_by_id(conn, id, images_dir, lang)
        }
        Err(err) => {
            if old_file != new_file {
                if let Some(new) = new_file.as_deref() {
                    images::remove_image_file(images_dir, new);
                }
            }
            Err(err)
        }
    }
}

pub fn delete_item(
    conn: &mut Connection,
    id: i64,
    images_dir: &Path,
    lang: Lang,
) -> Result<(), AppError> {
    let old_file: Option<String> = conn
        .query_row(
            "SELECT image_file FROM items WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| db_err(lang))?
        .ok_or_else(|| AppError::of(ErrorCode::NotFound, lang))?;
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| db_err(lang))?;
    tx.execute("DELETE FROM items WHERE id = ?1", params![id])
        .map_err(|_| db_err(lang))?;
    tx.commit().map_err(|_| db_err(lang))?;
    if let Some(file) = old_file.as_deref() {
        images::remove_image_file(images_dir, file);
    }
    Ok(())
}

pub(crate) fn validate_occurred_at(value: &str, lang: Lang) -> Result<String, AppError> {
    let parsed = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
        .map_err(|_| AppError::validation_key(lang, Key::InvalidDateTime))?;
    if parsed.format("%Y-%m-%dT%H:%M:%S").to_string() != value {
        return Err(AppError::validation_key(lang, Key::InvalidDateTime));
    }
    if parsed > Local::now().naive_local() {
        return Err(AppError::validation_key(lang, Key::FutureDateTime));
    }
    Ok(value.to_string())
}

fn validate_note(note: Option<&str>, lang: Lang) -> Result<Option<String>, AppError> {
    match note {
        None => Ok(None),
        Some(raw) => {
            let display = normalize_display(raw);
            if display.is_empty() {
                Ok(None)
            } else if display.chars().count() > 500 {
                Err(AppError::validation_key1(lang, Key::NoteTooLong, 500))
            } else {
                Ok(Some(display))
            }
        }
    }
}

type RawOperationRow = (
    i64,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    String,
);

fn get_operation(
    conn: &Connection,
    operation_id: i64,
    lang: Lang,
) -> Result<OperationRecord, AppError> {
    let row: Option<RawOperationRow> = conn
        .query_row(
            "SELECT id, kind, occurred_at, recipient_name_snapshot, recipient_position_snapshot, recipient_phone_snapshot, note, created_at FROM operations WHERE id = ?1",
            params![operation_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                ))
            },
        )
        .optional()
        .map_err(|_| db_err(lang))?;
    let (
        id,
        kind_raw,
        occurred_at,
        recipient_name,
        recipient_position,
        recipient_phone,
        note,
        created_at,
    ) = row.ok_or_else(|| AppError::of(ErrorCode::NotFound, lang))?;
    let kind = match kind_raw.as_str() {
        "inflow" => OperationKind::Inflow,
        "outflow" => OperationKind::Outflow,
        _ => return Err(db_err(lang)),
    };
    let mut stmt = conn
        .prepare(
            "SELECT item_id, item_name_snapshot, category_name_snapshot, quantity, supplier_name_snapshot, supplier_phone_snapshot FROM operation_lines WHERE operation_id = ?1 ORDER BY id ASC",
        )
        .map_err(|_| db_err(lang))?;
    let mapped = stmt
        .query_map(params![operation_id], |row| {
            Ok(OperationLine {
                item_id: row.get(0)?,
                item_name: row.get(1)?,
                category_name: row.get(2)?,
                quantity: row.get(3)?,
                supplier_name: row.get(4)?,
                supplier_phone: row.get(5)?,
            })
        })
        .map_err(|_| db_err(lang))?;
    let lines = mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| db_err(lang))?;
    let total_quantity = lines.iter().map(|line| line.quantity).sum();
    Ok(OperationRecord {
        id,
        kind,
        occurred_at,
        recipient_name,
        recipient_position,
        recipient_phone,
        note,
        lines,
        total_quantity,
        created_at,
    })
}

pub fn replenish_item(
    conn: &mut Connection,
    input: ReplenishInput,
    lang: Lang,
) -> Result<OperationRecord, AppError> {
    if !(1..=MAX_QUANTITY).contains(&input.quantity) {
        return Err(AppError::validation_key(lang, Key::InvalidQuantity));
    }
    let occurred_at = validate_occurred_at(&input.occurred_at, lang)?;
    let note = validate_note(input.note.as_deref(), lang)?;
    let supplier_display = match input
        .supplier_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw_name) => Some(validate_display_name(
            raw_name,
            200,
            lang,
            Key::NameRequired,
        )?),
        None => None,
    };
    if supplier_display.is_none()
        && input
            .supplier_phone
            .as_deref()
            .map(|value| !value.trim().is_empty())
            .unwrap_or(false)
    {
        return Err(AppError::validation_key(lang, Key::PhoneRequiresSupplier));
    }
    let supplier_phone = if supplier_display.is_some() {
        crate::text::validate_phone_opt(input.supplier_phone.as_deref(), lang)?
    } else {
        None
    };
    let operation_id = {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| db_err(lang))?;
        let exists: Option<i64> = tx
            .query_row(
                "SELECT id FROM items WHERE id = ?1",
                params![input.item_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| db_err(lang))?;
        if exists.is_none() {
            return Err(AppError::of(ErrorCode::NotFound, lang));
        }
        let now = now_local_iso();
        tx.execute(
            "UPDATE items SET current_balance = current_balance + ?1, updated_at = ?2 WHERE id = ?3",
            params![input.quantity, now, input.item_id],
        )
        .map_err(|_| db_err(lang))?;
        let (item_name, category_name): (String, String) = tx
            .query_row(
                "SELECT i.name, c.name FROM items i JOIN categories c ON c.id = i.category_id WHERE i.id = ?1",
                params![input.item_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| db_err(lang))?;
        let supplier_data = match supplier_display.as_deref() {
            Some(name) => {
                let (id, display_name, resulting_phone) =
                    find_or_create_supplier(&tx, name, supplier_phone.as_deref(), lang)?;
                Some((id, display_name, resulting_phone))
            }
            None => None,
        };
        tx.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot, note, created_at) \
             VALUES ('inflow', ?1, NULL, NULL, ?2, ?3)",
            params![occurred_at, note, now],
        )
        .map_err(|_| db_err(lang))?;
        let operation_id = tx.last_insert_rowid();
        let (supplier_id, supplier_name, supplier_phone_snapshot) = match supplier_data {
            Some((id, name, phone)) => (Some(id), Some(name), phone),
            None => (None, None, None),
        };
        tx.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, supplier_name_snapshot, supplier_phone_snapshot, quantity) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                operation_id,
                input.item_id,
                item_name,
                category_name,
                supplier_id,
                supplier_name,
                supplier_phone_snapshot,
                input.quantity
            ],
        )
        .map_err(|_| db_err(lang))?;
        tx.commit().map_err(|_| db_err(lang))?;
        operation_id
    };
    get_operation(conn, operation_id, lang)
}

pub fn issue_items(
    conn: &mut Connection,
    input: IssueInput,
    lang: Lang,
) -> Result<OperationRecord, AppError> {
    let recipient_display =
        validate_display_name(&input.recipient_name, 200, lang, Key::RecipientRequired)?;
    if input.lines.is_empty() {
        return Err(AppError::validation_key(lang, Key::NoIssueLines));
    }
    let mut seen = HashSet::new();
    for line in &input.lines {
        if !(1..=MAX_QUANTITY).contains(&line.quantity) {
            return Err(AppError::validation_key(lang, Key::InvalidQuantity));
        }
        if !seen.insert(line.item_id) {
            return Err(AppError::validation_key(lang, Key::DuplicateLine));
        }
    }
    let occurred_at = validate_occurred_at(&input.occurred_at, lang)?;
    let note = validate_note(input.note.as_deref(), lang)?;

    let operation_id = {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| db_err(lang))?;
        let (
            recipient_id,
            recipient_snapshot,
            recipient_position_snapshot,
            recipient_phone_snapshot,
        ) = find_or_create_recipient(
            &tx,
            &recipient_display,
            input.recipient_position.as_deref(),
            input.recipient_phone.as_deref(),
            lang,
        )?;
        let mut loaded: Vec<(i64, String, String, i64)> = Vec::with_capacity(input.lines.len());
        for line in &input.lines {
            let row: Option<(String, String, i64)> = tx
                .query_row(
                    "SELECT i.name, c.name, i.current_balance FROM items i JOIN categories c ON c.id = i.category_id WHERE i.id = ?1",
                    params![line.item_id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()
                .map_err(|_| db_err(lang))?;
            let Some((item_name, category_name, balance)) = row else {
                return Err(AppError::of(ErrorCode::NotFound, lang));
            };
            if balance == 0 {
                return Err(AppError::of(ErrorCode::OutOfStock, lang));
            }
            if line.quantity > balance {
                return Err(AppError::of(ErrorCode::InsufficientStock, lang));
            }
            loaded.push((line.item_id, item_name, category_name, line.quantity));
        }
        let now = now_local_iso();
        for (item_id, _, _, quantity) in &loaded {
            tx.execute(
                "UPDATE items SET current_balance = current_balance - ?1, updated_at = ?2 WHERE id = ?3",
                params![quantity, now, item_id],
            )
            .map_err(|_| db_err(lang))?;
        }
        tx.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot, recipient_position_snapshot, recipient_phone_snapshot, note, created_at) \
             VALUES ('outflow', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                occurred_at,
                recipient_id,
                recipient_snapshot,
                recipient_position_snapshot,
                recipient_phone_snapshot,
                note,
                now
            ],
        )
        .map_err(|_| db_err(lang))?;
        let operation_id = tx.last_insert_rowid();
        for (item_id, item_name, category_name, quantity) in &loaded {
            tx.execute(
                "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![operation_id, item_id, item_name, category_name, quantity],
            )
            .map_err(|_| db_err(lang))?;
        }
        tx.commit().map_err(|_| db_err(lang))?;
        operation_id
    };
    get_operation(conn, operation_id, lang)
}

pub fn cancel_operation(conn: &mut Connection, id: i64, lang: Lang) -> Result<(), AppError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| db_err(lang))?;
    let kind_raw: Option<String> = tx
        .query_row(
            "SELECT kind FROM operations WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| db_err(lang))?;
    let kind = match kind_raw.as_deref() {
        Some("inflow") => OperationKind::Inflow,
        Some("outflow") => OperationKind::Outflow,
        Some(_) => return Err(db_err(lang)),
        None => return Err(AppError::of(ErrorCode::NotFound, lang)),
    };
    let lines: Vec<(Option<i64>, i64)> = {
        let mut stmt = tx
            .prepare(
                "SELECT item_id, quantity FROM operation_lines WHERE operation_id = ?1 ORDER BY id ASC",
            )
            .map_err(|_| db_err(lang))?;
        let mapped = stmt
            .query_map(params![id], |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|_| db_err(lang))?;
        mapped
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| db_err(lang))?
    };
    let now = now_local_iso();
    for (item_id, quantity) in lines {
        let Some(item_id) = item_id else {
            continue;
        };
        match kind {
            OperationKind::Inflow => {
                let changed = tx
                    .execute(
                        "UPDATE items SET current_balance = current_balance - ?1, updated_at = ?2 WHERE id = ?3 AND current_balance >= ?1",
                        params![quantity, now, item_id],
                    )
                    .map_err(|_| db_err(lang))?;
                if changed == 0 {
                    return Err(AppError::with_key(
                        ErrorCode::InsufficientStock,
                        lang,
                        Key::CancelInsufficientStock,
                    ));
                }
            }
            OperationKind::Outflow => {
                let changed = tx
                    .execute(
                        "UPDATE items SET current_balance = current_balance + ?1, updated_at = ?2 WHERE id = ?3",
                        params![quantity, now, item_id],
                    )
                    .map_err(|_| db_err(lang))?;
                if changed == 0 {
                    return Err(AppError::of(ErrorCode::NotFound, lang));
                }
            }
        }
    }
    let deleted = tx
        .execute("DELETE FROM operations WHERE id = ?1", params![id])
        .map_err(|_| db_err(lang))?;
    if deleted == 0 {
        return Err(AppError::of(ErrorCode::NotFound, lang));
    }
    tx.commit().map_err(|_| db_err(lang))?;
    Ok(())
}

pub(crate) fn load_all_operations(
    conn: &Connection,
    lang: Lang,
) -> Result<Vec<OperationRecord>, AppError> {
    let mut line_stmt = conn
        .prepare(
            "SELECT operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity, supplier_name_snapshot, supplier_phone_snapshot FROM operation_lines ORDER BY id ASC",
        )
        .map_err(|_| db_err(lang))?;
    let line_rows = line_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                OperationLine {
                    item_id: row.get(1)?,
                    item_name: row.get(2)?,
                    category_name: row.get(3)?,
                    quantity: row.get(4)?,
                    supplier_name: row.get(5)?,
                    supplier_phone: row.get(6)?,
                },
            ))
        })
        .map_err(|_| db_err(lang))?;
    let mut lines_by_op: HashMap<i64, Vec<OperationLine>> = HashMap::new();
    for entry in line_rows {
        let (op_id, line) = entry.map_err(|_| db_err(lang))?;
        lines_by_op.entry(op_id).or_default().push(line);
    }
    drop(line_stmt);

    let mut op_stmt = conn
        .prepare(
            "SELECT id, kind, occurred_at, recipient_name_snapshot, recipient_position_snapshot, recipient_phone_snapshot, note, created_at FROM operations ORDER BY occurred_at DESC, id DESC",
        )
        .map_err(|_| db_err(lang))?;
    let ops = op_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, String>(7)?,
            ))
        })
        .map_err(|_| db_err(lang))?;
    let mut records = Vec::new();
    for row in ops {
        let (
            id,
            kind_raw,
            occurred_at,
            recipient_name,
            recipient_position,
            recipient_phone,
            note,
            created_at,
        ) = row.map_err(|_| db_err(lang))?;
        let kind = match kind_raw.as_str() {
            "inflow" => OperationKind::Inflow,
            "outflow" => OperationKind::Outflow,
            _ => return Err(db_err(lang)),
        };
        let lines = lines_by_op.remove(&id).unwrap_or_default();
        let total_quantity = lines.iter().map(|line| line.quantity).sum();
        records.push(OperationRecord {
            id,
            kind,
            occurred_at,
            recipient_name,
            recipient_position,
            recipient_phone,
            note,
            lines,
            total_quantity,
            created_at,
        });
    }
    Ok(records)
}

fn phone_like_digits(key: &str) -> Option<String> {
    let mut digits = String::new();
    for ch in key.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else if ch.is_whitespace() || matches!(ch, '+' | '-' | '(' | ')') {
            continue;
        } else {
            return None;
        }
    }
    if digits.is_empty() {
        return None;
    }
    if digits.len() > 3 {
        if let Some(rest) = digits.strip_prefix("994") {
            digits = rest.to_string();
        }
    }
    if digits.len() > 1 {
        if let Some(rest) = digits.strip_prefix('0') {
            digits = rest.to_string();
        }
    }
    Some(digits)
}

fn phone_matches(phone: Option<&str>, key: &str) -> bool {
    let Some(phone) = phone else {
        return false;
    };
    let Some(query_digits) = phone_like_digits(key) else {
        return false;
    };
    let phone_digits: String = phone.chars().filter(|ch| ch.is_ascii_digit()).collect();
    if phone_digits.is_empty() {
        return false;
    }
    phone_digits.contains(&query_digits)
}

pub(crate) fn validate_filter_date(value: &str, lang: Lang) -> Result<NaiveDate, AppError> {
    let parsed = NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| AppError::validation_key(lang, Key::InvalidDate))?;
    if parsed.format("%Y-%m-%d").to_string() != value {
        return Err(AppError::validation_key(lang, Key::InvalidDate));
    }
    Ok(parsed)
}

pub fn list_operations(
    conn: &Connection,
    filter: &OperationFilter,
    lang: Lang,
) -> Result<OperationListResponse, AppError> {
    let from_date = match filter.from_date.as_deref() {
        Some(value) if !value.trim().is_empty() => Some(validate_filter_date(value.trim(), lang)?),
        _ => None,
    };
    let to_date = match filter.to_date.as_deref() {
        Some(value) if !value.trim().is_empty() => Some(validate_filter_date(value.trim(), lang)?),
        _ => None,
    };
    if let (Some(from), Some(to)) = (from_date, to_date) {
        if from > to {
            return Err(AppError::validation_key(lang, Key::InvalidDateRange));
        }
    }
    let offset = filter.offset.unwrap_or(0);
    if offset < 0 {
        return Err(AppError::of(ErrorCode::Validation, lang));
    }
    let limit = filter.limit.unwrap_or(100).clamp(1, 1000) as usize;
    let search_key = filter
        .search
        .as_deref()
        .map(normalize_key)
        .filter(|key| !key.is_empty());
    let recipient_key = filter
        .recipient
        .as_deref()
        .map(normalize_key)
        .filter(|key| !key.is_empty());
    let from_bound = from_date.map(|d| format!("{d}T00:00:00"));
    let to_bound = to_date.map(|d| format!("{d}T23:59:59"));

    let all = load_all_operations(conn, lang)?;
    let filtered: Vec<OperationRecord> = all
        .into_iter()
        .filter(|op| {
            if let Some(kind) = filter.kind {
                if op.kind != kind {
                    return false;
                }
            }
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
            if let Some(key) = recipient_key.as_deref() {
                let Some(recipient) = op.recipient_name.as_deref() else {
                    return false;
                };
                if !normalize_key(recipient).contains(key) {
                    return false;
                }
            }
            if let Some(key) = search_key.as_deref() {
                let line_match = op.lines.iter().any(|line| {
                    normalize_key(&line.item_name).contains(key)
                        || normalize_key(&line.category_name).contains(key)
                        || line
                            .supplier_name
                            .as_deref()
                            .map(|name| normalize_key(name).contains(key))
                            .unwrap_or(false)
                        || phone_matches(line.supplier_phone.as_deref(), key)
                });
                let recipient_match = op
                    .recipient_name
                    .as_deref()
                    .map(|name| normalize_key(name).contains(key))
                    .unwrap_or(false)
                    || op
                        .recipient_position
                        .as_deref()
                        .map(|position| normalize_key(position).contains(key))
                        .unwrap_or(false)
                    || phone_matches(op.recipient_phone.as_deref(), key);
                let note_match = op
                    .note
                    .as_deref()
                    .map(|note| normalize_key(note).contains(key))
                    .unwrap_or(false);
                if !(line_match || recipient_match || note_match) {
                    return false;
                }
            }
            true
        })
        .collect();
    let total = filtered.len() as i64;
    let items = filtered
        .into_iter()
        .skip(offset as usize)
        .take(limit)
        .collect();
    Ok(OperationListResponse { items, total })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;
    use crate::test_util::temp_test_dir;
    use image::{ImageBuffer, ImageFormat, Rgb};

    fn past() -> String {
        "2025-01-15T10:30:00".to_string()
    }

    fn item(conn: &mut Connection, name: &str, category: &str, qty: i64) -> StockItem {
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
    }

    #[test]
    fn create_item_with_initial_stock_logs_inflow_and_zero_does_not() {
        let mut conn = open_memory();
        let created = item(&mut conn, "A5 Journal", "Journals", 10);
        assert_eq!(created.current_balance, 10);
        assert_eq!(created.status, StockStatus::InStock);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1);
        assert_eq!(journal.items[0].kind, OperationKind::Inflow);
        assert_eq!(journal.items[0].total_quantity, 10);
        assert_eq!(journal.items[0].lines[0].item_name, "A5 Journal");
        assert_eq!(journal.items[0].lines[0].category_name, "Journals");

        let zero = item(&mut conn, "Leaflet", "Flyers", 0);
        assert_eq!(zero.status, StockStatus::Out);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1);
        let categories = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Category,
            Lang::En,
        )
        .unwrap();
        assert_eq!(categories.len(), 2);
    }

    #[test]
    fn create_item_upserts_existing_and_validates_quantity_name() {
        let mut conn = open_memory();
        let existing = item(&mut conn, "A5 Journal", "Journals", 10);
        let upserted = create_item(
            &mut conn,
            CreateItemInput {
                name: " a5   journal ".into(),
                category_name: "Booklets".into(),
                initial_quantity: 2,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(upserted.id, existing.id);
        assert_eq!(upserted.name, "A5 Journal");
        assert_eq!(upserted.category_name, "Booklets");
        assert_eq!(upserted.current_balance, 12);
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.total, 1);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 2);
        let latest = &journal.items[0];
        assert_eq!(latest.lines[0].item_name, "A5 Journal");
        assert_eq!(latest.lines[0].category_name, "Booklets");
        let old = journal.items.iter().find(|op| op.id != latest.id).unwrap();
        assert_eq!(old.lines[0].category_name, "Journals");

        let zero = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5 Journal".into(),
                category_name: "Posters".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: Some("Ignored".into()),
                supplier_phone: Some("not-a-phone".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(zero.current_balance, 12);
        assert_eq!(zero.category_name, "Posters");
        assert_eq!(zero.last_supplier_name, None);
        let supplier_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM suppliers", [], |r| r.get(0))
            .unwrap();
        assert_eq!(supplier_count, 0);

        let bad_qty = create_item(
            &mut conn,
            CreateItemInput {
                name: "Bad".into(),
                category_name: "Other".into(),
                initial_quantity: -1,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(bad_qty.code, "validation");
        let long_name = "x".repeat(251);
        let too_long = create_item(
            &mut conn,
            CreateItemInput {
                name: long_name,
                category_name: "Other".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(too_long.code, "validation");
    }

    #[test]
    fn update_item_changes_name_category_image_preserves_stock_and_history() {
        let dir = temp_test_dir("queries-update");
        let images_dir = dir.join("images");
        let mut conn = open_memory();
        let created = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 10,
                image_source_path: None,

                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let other = item(&mut conn, "Poster", "Posters", 3);
        let dup = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "poster".into(),
                category_name: "Journals".into(),
                current_balance: 10,
                image_source_path: None,
                remove_image: false,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(dup.code, "duplicate");
        let updated = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "A5 Journal 2026".into(),
                category_name: "Booklets".into(),
                current_balance: 10,
                image_source_path: None,
                remove_image: false,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        assert_eq!(updated.name, "A5 Journal 2026");
        assert_eq!(updated.category_name, "Booklets");
        assert_eq!(updated.current_balance, 10);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        let inflow = journal
            .items
            .iter()
            .find(|op| {
                op.kind == OperationKind::Inflow
                    && op.lines.iter().any(|line| line.item_name == "A5")
            })
            .unwrap();
        assert_eq!(inflow.lines[0].item_name, "A5");
        assert_eq!(inflow.lines[0].category_name, "Journals");
        assert_ne!(other.id, created.id);

        // Image replace and remove.
        let src = dir.join("pic.png");
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(32, 32, Rgb([10, 20, 30]));
        img.save_with_format(&src, ImageFormat::Png).unwrap();
        let with_image = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "A5 Journal 2026".into(),
                category_name: "Booklets".into(),
                current_balance: 10,
                image_source_path: Some(src.to_string_lossy().to_string()),
                remove_image: false,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let first_file = with_image.image_file.clone().unwrap();
        assert!(Path::new(&first_file).is_absolute());
        assert!(Path::new(&first_file).exists());
        let replaced = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "A5 Journal 2026".into(),
                category_name: "Booklets".into(),
                current_balance: 10,
                image_source_path: Some(src.to_string_lossy().to_string()),
                remove_image: false,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let second_file = replaced.image_file.unwrap();
        assert_ne!(first_file, second_file);
        assert!(!Path::new(&first_file).exists());
        let removed = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "A5 Journal 2026".into(),
                category_name: "Booklets".into(),
                current_balance: 10,
                image_source_path: None,
                remove_image: true,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        assert!(removed.image_file.is_none());
        assert!(!Path::new(&second_file).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn update_item_changes_current_balance_silently_and_validates_bounds() {
        let mut conn = open_memory();
        let created = item(&mut conn, "A5 Journal", "Journals", 10);
        let updated = update_item(
            &mut conn,
            created.id,
            UpdateItemInput {
                name: "A5 Journal".into(),
                category_name: "Journals".into(),
                current_balance: 7,
                image_source_path: None,
                remove_image: false,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(updated.current_balance, 7);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1);
        assert_eq!(journal.items[0].total_quantity, 10);

        for bad in [-1, 1_000_000] {
            let err = update_item(
                &mut conn,
                created.id,
                UpdateItemInput {
                    name: "A5 Journal".into(),
                    category_name: "Journals".into(),
                    current_balance: bad,
                    image_source_path: None,
                    remove_image: false,
                },
                Path::new(""),
                Lang::En,
            )
            .unwrap_err();
            assert_eq!(err.code, "validation");
        }
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 7);
    }

    #[test]
    fn cancel_operation_restores_stock_and_deletes_record() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        let inflow = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: a.id,
                quantity: 5,
                occurred_at: past(),
                note: Some("delivery".into()),
                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 15);

        cancel_operation(&mut conn, inflow.id, Lang::En).unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 10);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1);
        assert!(journal.items.iter().all(|op| op.id != inflow.id));
        let line_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM operation_lines WHERE operation_id = ?1",
                params![inflow.id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(line_count, 0);

        let outflow = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 3,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 7);
        cancel_operation(&mut conn, outflow.id, Lang::En).unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 10);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1);
        assert!(journal.items.iter().all(|op| op.id != outflow.id));

        let missing = cancel_operation(&mut conn, inflow.id, Lang::En).unwrap_err();
        assert_eq!(missing.code, "not_found");
    }

    #[test]
    fn cancel_operation_restores_bulk_outflow_atomically() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        let b = item(&mut conn, "Poster", "Posters", 8);
        let outflow = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![
                    crate::models::IssueLineInput {
                        item_id: a.id,
                        quantity: 3,
                    },
                    crate::models::IssueLineInput {
                        item_id: b.id,
                        quantity: 4,
                    },
                ],
                recipient_name: "Team".into(),
                occurred_at: past(),
                note: None,
                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        let before = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            before
                .items
                .iter()
                .find(|i| i.id == a.id)
                .unwrap()
                .current_balance,
            7
        );
        assert_eq!(
            before
                .items
                .iter()
                .find(|i| i.id == b.id)
                .unwrap()
                .current_balance,
            4
        );

        cancel_operation(&mut conn, outflow.id, Lang::En).unwrap();
        let after = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            after
                .items
                .iter()
                .find(|i| i.id == a.id)
                .unwrap()
                .current_balance,
            10
        );
        assert_eq!(
            after
                .items
                .iter()
                .find(|i| i.id == b.id)
                .unwrap()
                .current_balance,
            8
        );
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 2);
        assert!(journal
            .items
            .iter()
            .all(|op| op.kind == OperationKind::Inflow));
    }

    #[test]
    fn cancel_operation_blocks_insufficient_inflow_and_rolls_back_all_lines() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        let initial_id = list_operations(&conn, &OperationFilter::default(), Lang::En)
            .unwrap()
            .items[0]
            .id;
        issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 7,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 3);
        let err = cancel_operation(&mut conn, initial_id, Lang::En).unwrap_err();
        assert_eq!(err.code, "insufficient_stock");
        assert_eq!(err.message, "Insufficient stock to cancel this inflow");
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 3);
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert!(journal.items.iter().any(|op| op.id == initial_id));

        let c1 = item(&mut conn, "C1", "Cat", 10);
        let c2 = item(&mut conn, "C2", "Cat", 10);
        conn.execute(
            "INSERT INTO operations (kind, occurred_at, created_at) VALUES ('inflow', ?1, ?1)",
            params![past()],
        )
        .unwrap();
        let multi_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity) VALUES (?1, ?2, 'C1', 'Cat', 8)",
            params![multi_id, c1.id],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity) VALUES (?1, ?2, 'C2', 'Cat', 12)",
            params![multi_id, c2.id],
        )
        .unwrap();
        let err = cancel_operation(&mut conn, multi_id, Lang::En).unwrap_err();
        assert_eq!(err.code, "insufficient_stock");
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == c1.id)
                .unwrap()
                .current_balance,
            10
        );
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == c2.id)
                .unwrap()
                .current_balance,
            10
        );
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        let multi = journal.items.iter().find(|op| op.id == multi_id).unwrap();
        assert_eq!(multi.lines.len(), 2);
    }

    #[test]
    fn cancel_operation_skips_deleted_item_line_and_restores_last_supplier_fallback() {
        let mut conn = open_memory();
        let created = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        let earlier = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: created.id,
                quantity: 5,
                occurred_at: past(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("0501234567".into()),
            },
            Lang::En,
        )
        .unwrap();
        let newer = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: created.id,
                quantity: 2,
                occurred_at: "2025-01-16T10:30:00".into(),
                note: None,
                supplier_name: Some("NewCo".into()),
                supplier_phone: Some("0559876543".into()),
            },
            Lang::En,
        )
        .unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 7);
        assert_eq!(stock.items[0].last_supplier_name.as_deref(), Some("NewCo"));

        cancel_operation(&mut conn, newer.id, Lang::En).unwrap();
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 5);
        assert_eq!(
            stock.items[0].last_supplier_name.as_deref(),
            Some("PaperCo")
        );
        assert_eq!(
            stock.items[0].last_supplier_phone.as_deref(),
            Some("+994 50 123 45 67")
        );

        delete_item(&mut conn, created.id, Path::new(""), Lang::En).unwrap();
        cancel_operation(&mut conn, earlier.id, Lang::En).unwrap();
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 0);
    }

    #[test]
    fn create_item_cleans_up_new_image_on_transaction_failure() {
        let dir = temp_test_dir("queries-cleanup");
        let images_dir = dir.join("images");
        let src = dir.join("pic.png");
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(16, 16, Rgb([1, 2, 3]));
        img.save_with_format(&src, ImageFormat::Png).unwrap();
        let mut conn = open_memory();
        conn.execute_batch(
            "CREATE TRIGGER fail_item_insert BEFORE INSERT ON items BEGIN SELECT RAISE(ABORT, 'boom'); END;",
        )
        .unwrap();
        let err = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 2,
                image_source_path: Some(src.to_string_lossy().to_string()),
                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(err.code, "db_error");
        let count = std::fs::read_dir(&images_dir)
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(count, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn create_item_upsert_preserves_or_replaces_cover_image() {
        let dir = temp_test_dir("queries-upsert-image");
        let images_dir = dir.join("images");
        let src1 = dir.join("pic1.png");
        let src2 = dir.join("pic2.png");
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(16, 16, Rgb([1, 2, 3]));
        img.save_with_format(&src1, ImageFormat::Png).unwrap();
        let img2: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(16, 16, Rgb([9, 8, 7]));
        img2.save_with_format(&src2, ImageFormat::Png).unwrap();
        let mut conn = open_memory();
        let created = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 1,
                image_source_path: Some(src1.to_string_lossy().to_string()),
                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let first = created.image_file.clone().unwrap();
        let preserved = create_item(
            &mut conn,
            CreateItemInput {
                name: "a5".into(),
                category_name: "Journals".into(),
                initial_quantity: 1,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        assert_eq!(preserved.image_file.as_deref(), Some(first.as_str()));
        assert!(Path::new(&first).exists());
        let replaced = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 1,
                image_source_path: Some(src2.to_string_lossy().to_string()),
                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let second = replaced.image_file.unwrap();
        assert_ne!(first, second);
        assert!(!Path::new(&first).exists());
        assert!(Path::new(&second).exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn delete_item_preserves_snapshots_and_removes_image() {
        let dir = temp_test_dir("queries-delete");
        let images_dir = dir.join("images");
        let src = dir.join("pic.png");
        let img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::from_pixel(16, 16, Rgb([1, 2, 3]));
        img.save_with_format(&src, ImageFormat::Png).unwrap();
        let mut conn = open_memory();
        let created = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 5,
                image_source_path: Some(src.to_string_lossy().to_string()),

                supplier_name: None,
                supplier_phone: None,
            },
            &images_dir,
            Lang::En,
        )
        .unwrap();
        let image_path = created.image_file.unwrap();
        delete_item(&mut conn, created.id, &images_dir, Lang::En).unwrap();
        assert!(!Path::new(&image_path).exists());
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.items[0].lines[0].item_id, None);
        assert_eq!(journal.items[0].lines[0].item_name, "A5");
        assert_eq!(journal.items[0].lines[0].category_name, "Journals");
        let missing = delete_item(&mut conn, 9999, &images_dir, Lang::En).unwrap_err();
        assert_eq!(missing.code, "not_found");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn list_stock_filters_sorts_and_computes_global_summary() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5 Journal", "Journals", 10);
        let low = item(&mut conn, "Broşur", "Flyers", 3);
        let out = item(&mut conn, "Poster 100%", "Posters", 0);
        let by_category = item(&mut conn, "Booklet", "Journals", 7);
        let response = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(response.items.len(), 4);
        assert_eq!(response.summary.item_count, 4);
        assert_eq!(response.summary.total_units, 20);
        assert_eq!(response.summary.low_stock_count, 1);
        assert_eq!(response.summary.out_of_stock_count, 1);
        assert_eq!(response.summary.low_stock_threshold, 5);

        let filtered = list_stock(
            &conn,
            &StockFilter {
                status: StockStatusFilter::Low,
                ..Default::default()
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(filtered.total, 1);
        assert_eq!(filtered.items[0].id, low.id);
        assert_eq!(filtered.summary.item_count, 4);

        let searched = list_stock(
            &conn,
            &StockFilter {
                search: Some("%".into()),
                ..Default::default()
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(searched.total, 1);
        assert_eq!(searched.items[0].id, out.id);

        let by_cat = list_stock(
            &conn,
            &StockFilter {
                category_id: Some(a.category_id),
                ..Default::default()
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(by_cat.total, 2);

        let stock_desc = list_stock(
            &conn,
            &StockFilter {
                sort: StockSort::StockDesc,
                ..Default::default()
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(stock_desc.items[0].id, a.id);
        assert_eq!(stock_desc.items[1].id, by_category.id);
        assert_eq!(stock_desc.items[3].id, out.id);
    }

    #[test]
    fn replenish_and_issue_update_balance_and_log_snapshots() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        let op = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: a.id,
                quantity: 5,
                occurred_at: past(),
                note: Some("  delivery  ".into()),

                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(op.kind, OperationKind::Inflow);
        assert_eq!(op.total_quantity, 5);
        assert_eq!(op.note.as_deref(), Some("delivery"));
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 15);

        let issued = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 3,
                }],
                recipient_name: " Marketing Dept ".into(),
                occurred_at: past(),
                note: Some("event".into()),

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(issued.kind, OperationKind::Outflow);
        assert_eq!(issued.recipient_name.as_deref(), Some("Marketing Dept"));
        assert_eq!(issued.total_quantity, 3);
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.items[0].current_balance, 12);
        let recipients = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert_eq!(recipients.len(), 1);
        assert_eq!(recipients[0].name, "Marketing Dept");
        assert_eq!(recipients[0].usage_count, 1);

        let again = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "marketing dept".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(again.recipient_name.as_deref(), Some("Marketing Dept"));
        let recipients = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert_eq!(recipients.len(), 1);
        assert_eq!(recipients[0].usage_count, 2);
    }

    #[test]
    fn supplier_metadata_create_replenish_prefill_and_clear() {
        let mut conn = open_memory();
        let created = create_item(
            &mut conn,
            CreateItemInput {
                name: "A5".into(),
                category_name: "Journals".into(),
                initial_quantity: 5,
                image_source_path: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("0501234567".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(created.last_supplier_name.as_deref(), Some("PaperCo"));
        assert_eq!(
            created.last_supplier_phone.as_deref(),
            Some("+994 50 123 45 67")
        );
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(
            journal.items[0].lines[0].supplier_name.as_deref(),
            Some("PaperCo")
        );
        assert_eq!(
            journal.items[0].lines[0].supplier_phone.as_deref(),
            Some("+994 50 123 45 67")
        );

        let tracked = create_item(
            &mut conn,
            CreateItemInput {
                name: "B5".into(),
                category_name: "Journals".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: None,
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        let other = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 2,
                occurred_at: past(),
                note: None,
                supplier_name: Some("OtherCo".into()),
                supplier_phone: Some("+994 55 111 22 33".into()),
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(other.lines[0].supplier_name.as_deref(), Some("OtherCo"));
        assert_eq!(
            other.lines[0].supplier_phone.as_deref(),
            Some("+994 55 111 22 33")
        );
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(stock.total, 2);
        let tracked_row = stock.items.iter().find(|r| r.id == tracked.id).unwrap();
        assert_eq!(tracked_row.last_supplier_name.as_deref(), Some("OtherCo"));
        assert_eq!(
            tracked_row.last_supplier_phone.as_deref(),
            Some("+994 55 111 22 33")
        );

        // An older occurred_at entry inserted later must not become the last supplier.
        let old_entry = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 1,
                occurred_at: "2025-01-01T10:30:00".into(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(old_entry.lines[0].supplier_name.as_deref(), Some("PaperCo"));
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        let tracked_row = stock.items.iter().find(|r| r.id == tracked.id).unwrap();
        assert_eq!(tracked_row.last_supplier_name.as_deref(), Some("OtherCo"));

        // Null preserves supplier phone; empty string clears it.
        let preserved = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 1,
                occurred_at: "2025-03-01T10:30:00".into(),
                note: None,
                supplier_name: Some("paperco".into()),
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(
            preserved.lines[0].supplier_phone.as_deref(),
            Some("+994 50 123 45 67")
        );
        assert_eq!(preserved.lines[0].supplier_name.as_deref(), Some("PaperCo"));
        let cleared = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 1,
                occurred_at: "2025-04-01T10:30:00".into(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("".into()),
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(cleared.lines[0].supplier_phone, None);
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        let tracked_row = stock.items.iter().find(|r| r.id == tracked.id).unwrap();
        assert_eq!(tracked_row.last_supplier_name.as_deref(), Some("PaperCo"));
        assert_eq!(tracked_row.last_supplier_phone, None);

        let bad = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 1,
                occurred_at: "2025-05-01T10:30:00".into(),
                note: None,
                supplier_name: None,
                supplier_phone: Some("+994 50 123 45 67".into()),
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(bad.code, "validation");
        let invalid = replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: tracked.id,
                quantity: 1,
                occurred_at: "2025-05-01T10:30:00".into(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("123".into()),
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(invalid.code, "validation");
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        let tracked_row = stock.items.iter().find(|r| r.id == tracked.id).unwrap();
        assert_eq!(tracked_row.current_balance, 5);
    }

    #[test]
    fn supplier_phone_without_name_rejected_and_zero_quantity_ignores_supplier() {
        let mut conn = open_memory();
        let bad = create_item(
            &mut conn,
            CreateItemInput {
                name: "Bad".into(),
                category_name: "Journals".into(),
                initial_quantity: 2,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: Some("+994 50 123 45 67".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(bad.code, "validation");
        let zero = create_item(
            &mut conn,
            CreateItemInput {
                name: "Zero".into(),
                category_name: "Journals".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("not-a-phone".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(zero.current_balance, 0);
        let zero_phone_only = create_item(
            &mut conn,
            CreateItemInput {
                name: "Zero two".into(),
                category_name: "Journals".into(),
                initial_quantity: 0,
                image_source_path: None,
                supplier_name: None,
                supplier_phone: Some("+994 50 123 45 67".into()),
            },
            Path::new(""),
            Lang::En,
        )
        .unwrap();
        assert_eq!(zero_phone_only.current_balance, 0);
        let suppliers: i64 = conn
            .query_row("SELECT COUNT(*) FROM suppliers", [], |r| r.get(0))
            .unwrap();
        assert_eq!(suppliers, 0);
        let ops = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(ops.total, 0);
    }

    #[test]
    fn issue_recipient_metadata_snapshots_preserve_clear_and_rollback() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        let first = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: Some("Manager".into()),
                recipient_phone: Some("0501234567".into()),
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(first.recipient_position.as_deref(), Some("Manager"));
        assert_eq!(first.recipient_phone.as_deref(), Some("+994 50 123 45 67"));
        let rows = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert_eq!(rows[0].position.as_deref(), Some("Manager"));
        assert_eq!(rows[0].contact_phone.as_deref(), Some("+994 50 123 45 67"));

        let preserved = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(preserved.recipient_name.as_deref(), Some("Marketing"));
        assert_eq!(preserved.recipient_position.as_deref(), Some("Manager"));
        assert_eq!(
            preserved.recipient_phone.as_deref(),
            Some("+994 50 123 45 67")
        );

        let cleared = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: Some("".into()),
                recipient_phone: Some("".into()),
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(cleared.recipient_position, None);
        assert_eq!(cleared.recipient_phone, None);
        let rows = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert_eq!(rows[0].position, None);
        assert_eq!(rows[0].contact_phone, None);

        let before = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        let bad = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 99,
                }],
                recipient_name: "New Rec".into(),
                occurred_at: past(),
                note: None,
                recipient_position: Some("Director".into()),
                recipient_phone: Some("0559876543".into()),
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(bad.code, "insufficient_stock");
        let rows = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert_eq!(rows.len(), 1);
        let after = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            after.items[0].current_balance,
            before.items[0].current_balance
        );
        let invalid = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: None,
                recipient_phone: Some("123".into()),
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(invalid.code, "validation");
    }

    #[test]
    fn journal_search_matches_supplier_recipient_metadata_and_phone_digits() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 10);
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: a.id,
                quantity: 2,
                occurred_at: past(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("+994 50 123 45 67".into()),
            },
            Lang::En,
        )
        .unwrap();
        issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "Marketing".into(),
                occurred_at: past(),
                note: None,
                recipient_position: Some("Manager".into()),
                recipient_phone: Some("+994 55 987 65 43".into()),
            },
            Lang::En,
        )
        .unwrap();
        for (query, expected_kind) in [
            ("paperco", OperationKind::Inflow),
            ("501234567", OperationKind::Inflow),
            ("manager", OperationKind::Outflow),
            ("559876543", OperationKind::Outflow),
        ] {
            let result = list_operations(
                &conn,
                &OperationFilter {
                    search: Some(query.into()),
                    ..Default::default()
                },
                Lang::En,
            )
            .unwrap();
            assert_eq!(result.total, 1, "{query}");
            assert_eq!(result.items[0].kind, expected_kind, "{query}");
        }
    }

    #[test]
    fn journal_phone_search_requires_phone_like_query_and_normalizes_prefix() {
        let mut conn = open_memory();
        let a5 = item(&mut conn, "A5", "Journals", 10);
        let flyer = item(&mut conn, "Flyer", "Flyers", 10);
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: flyer.id,
                quantity: 2,
                occurred_at: past(),
                note: None,
                supplier_name: Some("PaperCo".into()),
                supplier_phone: Some("+994 50 123 45 67".into()),
            },
            Lang::En,
        )
        .unwrap();
        let search = |query: &str| {
            list_operations(
                &conn,
                &OperationFilter {
                    search: Some(query.into()),
                    ..Default::default()
                },
                Lang::En,
            )
            .unwrap()
        };

        let a5_matches = search("A5");
        assert_eq!(a5_matches.total, 1);
        assert_eq!(a5_matches.items[0].lines[0].item_name, "A5");
        assert!(!a5_matches
            .items
            .iter()
            .any(|op| op.lines[0].item_name == "Flyer"));

        for query in ["0501234567", "501234567", "+994 50 123 45 67"] {
            let phone_matches = search(query);
            assert_eq!(phone_matches.total, 1, "{query}");
            assert_eq!(
                phone_matches.items[0].lines[0].supplier_name.as_deref(),
                Some("PaperCo")
            );
        }

        assert_eq!(search("+").total, 0);
        assert_eq!(search("999").total, 0);
        let _ = a5;
    }

    #[test]
    fn issue_guards_and_future_or_invalid_quantities_rejected_without_mutation() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 5);
        let out = item(&mut conn, "Flyer", "Flyers", 0);
        let over = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 6,
                }],
                recipient_name: "R".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(over.code, "insufficient_stock");
        let zero = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: out.id,
                    quantity: 1,
                }],
                recipient_name: "R".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(zero.code, "out_of_stock");
        let future = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "R".into(),
                occurred_at: "2999-01-01T00:00:00".into(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(future.code, "validation");
        let dup = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![
                    crate::models::IssueLineInput {
                        item_id: a.id,
                        quantity: 1,
                    },
                    crate::models::IssueLineInput {
                        item_id: a.id,
                        quantity: 1,
                    },
                ],
                recipient_name: "R".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(dup.code, "validation");
        let no_lines = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![],
                recipient_name: "R".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(no_lines.code, "validation");
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        let balance_a = stock
            .items
            .iter()
            .find(|i| i.id == a.id)
            .unwrap()
            .current_balance;
        assert_eq!(balance_a, 5);
        let recipients = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert!(recipients.is_empty());
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 1); // only the item with positive initial stock produced an inflow
    }

    #[test]
    fn bulk_issue_is_atomic_and_creates_one_outflow_with_multiple_lines() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5", "Journals", 5);
        let b = item(&mut conn, "Broşur", "Flyers", 2);
        let failed = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![
                    crate::models::IssueLineInput {
                        item_id: a.id,
                        quantity: 2,
                    },
                    crate::models::IssueLineInput {
                        item_id: b.id,
                        quantity: 3,
                    },
                ],
                recipient_name: "New Recipient".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(failed.code, "insufficient_stock");
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == a.id)
                .unwrap()
                .current_balance,
            5
        );
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == b.id)
                .unwrap()
                .current_balance,
            2
        );
        let recipients = crate::dictionaries::list_dictionary(
            &conn,
            crate::models::DictKind::Recipient,
            Lang::En,
        )
        .unwrap();
        assert!(recipients.is_empty());
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(journal.total, 2);

        let bulk = issue_items(
            &mut conn,
            IssueInput {
                lines: vec![
                    crate::models::IssueLineInput {
                        item_id: a.id,
                        quantity: 2,
                    },
                    crate::models::IssueLineInput {
                        item_id: b.id,
                        quantity: 1,
                    },
                ],
                recipient_name: "New Recipient".into(),
                occurred_at: past(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(bulk.lines.len(), 2);
        assert_eq!(bulk.total_quantity, 3);
        let stock = list_stock(&conn, &StockFilter::default(), Path::new(""), Lang::En).unwrap();
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == a.id)
                .unwrap()
                .current_balance,
            3
        );
        assert_eq!(
            stock
                .items
                .iter()
                .find(|i| i.id == b.id)
                .unwrap()
                .current_balance,
            1
        );
        let journal = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert!(journal.items.iter().any(|op| op.id == bulk.id));
        assert_eq!(journal.total, 3);
    }

    #[test]
    fn journal_filters_search_pagination_and_literal_wildcards() {
        let mut conn = open_memory();
        let a = item(&mut conn, "A5 Journal", "Journals", 0);
        let b = item(&mut conn, "Poster 100%", "Posters", 0);
        replenish_item(
            &mut conn,
            ReplenishInput {
                item_id: a.id,
                quantity: 20,
                occurred_at: "2025-01-10T09:00:00".into(),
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
                item_id: b.id,
                quantity: 20,
                occurred_at: "2025-01-11T09:00:00".into(),
                note: None,

                supplier_name: None,
                supplier_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: a.id,
                    quantity: 1,
                }],
                recipient_name: "Marketing 50%".into(),
                occurred_at: "2025-02-01T10:00:00".into(),
                note: Some("special_event".into()),

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();
        issue_items(
            &mut conn,
            IssueInput {
                lines: vec![crate::models::IssueLineInput {
                    item_id: b.id,
                    quantity: 2,
                }],
                recipient_name: "Sales".into(),
                occurred_at: "2025-02-03T23:59:59".into(),
                note: None,

                recipient_position: None,
                recipient_phone: None,
            },
            Lang::En,
        )
        .unwrap();

        let all = list_operations(&conn, &OperationFilter::default(), Lang::En).unwrap();
        assert_eq!(all.total, 4);
        assert!(all.items[0].occurred_at >= all.items[1].occurred_at);
        let outflows = list_operations(
            &conn,
            &OperationFilter {
                kind: Some(OperationKind::Outflow),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(outflows.total, 2);

        let ranged = list_operations(
            &conn,
            &OperationFilter {
                from_date: Some("2025-02-01".into()),
                to_date: Some("2025-02-01".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(ranged.total, 1);
        assert_eq!(ranged.items[0].occurred_at, "2025-02-01T10:00:00");

        let one_sided = list_operations(
            &conn,
            &OperationFilter {
                from_date: Some("2025-02-03".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(one_sided.total, 1);

        let search_wild = list_operations(
            &conn,
            &OperationFilter {
                search: Some("100%".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(search_wild.total, 2);
        assert!(search_wild
            .items
            .iter()
            .all(|op| op.lines[0].item_name == "Poster 100%"));

        let search_note = list_operations(
            &conn,
            &OperationFilter {
                search: Some("SPECIAL".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(search_note.total, 1);

        let recipient = list_operations(
            &conn,
            &OperationFilter {
                recipient: Some("50%".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(recipient.total, 1);

        let paged = list_operations(
            &conn,
            &OperationFilter {
                limit: Some(2),
                offset: Some(1),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(paged.total, 4);
        assert_eq!(paged.items.len(), 2);

        let reversed = list_operations(
            &conn,
            &OperationFilter {
                from_date: Some("2025-02-05".into()),
                to_date: Some("2025-02-01".into()),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap_err();
        assert_eq!(reversed.code, "validation");

        let clamped = list_operations(
            &conn,
            &OperationFilter {
                limit: Some(5000),
                ..Default::default()
            },
            Lang::En,
        )
        .unwrap();
        assert_eq!(clamped.items.len(), 4);
    }
}
