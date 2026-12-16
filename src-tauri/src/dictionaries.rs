use crate::i18n::{Key, Lang};
use crate::models::{
    AppError, DictKind, DictionaryRow, ErrorCode, ItemSuggestion, RecipientSuggestion,
    SupplierSuggestion,
};
use crate::text::{
    az_compare, normalize_display, normalize_key, validate_display_name, validate_phone_opt,
};
use rusqlite::{params, Connection, ErrorCode as SqliteErrorCode, OptionalExtension};

fn table_for(kind: DictKind) -> Option<&'static str> {
    match kind {
        DictKind::Category => Some("categories"),
        DictKind::Recipient => Some("recipients"),
        DictKind::Supplier => Some("suppliers"),
        DictKind::Item => None,
    }
}

fn max_len(kind: DictKind) -> usize {
    match kind {
        DictKind::Category => 150,
        DictKind::Recipient => 200,
        DictKind::Supplier => 200,
        DictKind::Item => 250,
    }
}

fn empty_key(kind: DictKind) -> Key {
    match kind {
        DictKind::Category => Key::CategoryRequired,
        DictKind::Recipient => Key::RecipientRequired,
        DictKind::Supplier => Key::NameRequired,
        DictKind::Item => Key::NameRequired,
    }
}

pub fn usage_count(conn: &Connection, kind: DictKind, id: i64) -> Result<i64, AppError> {
    let sql = match kind {
        DictKind::Category => "SELECT COUNT(*) FROM items WHERE category_id = ?1",
        DictKind::Item => "SELECT COUNT(*) FROM operation_lines WHERE item_id = ?1",
        DictKind::Recipient => "SELECT COUNT(*) FROM operations WHERE recipient_id = ?1",
        DictKind::Supplier => "SELECT COUNT(*) FROM operation_lines WHERE supplier_id = ?1",
    };
    conn.query_row(sql, params![id], |row| row.get(0))
        .map_err(|_| AppError::of(ErrorCode::DbError, Lang::En))
}

fn fetch_row(
    conn: &Connection,
    kind: DictKind,
    id: i64,
    lang: Lang,
) -> Result<DictionaryRow, AppError> {
    let not_found = || AppError::of(ErrorCode::NotFound, lang);
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    match kind {
        DictKind::Category => {
            let row = conn
                .query_row(
                    "SELECT c.id, c.name, c.created_at, (SELECT COUNT(*) FROM items i WHERE i.category_id = c.id) FROM categories c WHERE c.id = ?1",
                    params![id],
                    |row| {
                        Ok(DictionaryRow {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            created_at: row.get(2)?,
                            usage_count: row.get(3)?,
                            category_name: None,
                            position: None,
                            contact_phone: None,
                        })
                    },
                )
                .optional()
                .map_err(|_| db_error())?;
            row.ok_or_else(not_found)
        }
        DictKind::Item => {
            let row = conn
                .query_row(
                    "SELECT i.id, i.name, i.created_at, c.name, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.item_id = i.id) FROM items i JOIN categories c ON c.id = i.category_id WHERE i.id = ?1",
                    params![id],
                    |row| {
                        Ok(DictionaryRow {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            created_at: row.get(2)?,
                            category_name: Some(row.get(3)?),
                            usage_count: row.get(4)?,
                            position: None,
                            contact_phone: None,
                        })
                    },
                )
                .optional()
                .map_err(|_| db_error())?;
            row.ok_or_else(not_found)
        }
        DictKind::Recipient => {
            let row = conn
                .query_row(
                    "SELECT r.id, r.name, r.created_at, r.position, r.contact_phone, (SELECT COUNT(*) FROM operations o WHERE o.recipient_id = r.id) FROM recipients r WHERE r.id = ?1",
                    params![id],
                    |row| {
                        Ok(DictionaryRow {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            created_at: row.get(2)?,
                            position: row.get(3)?,
                            contact_phone: row.get(4)?,
                            usage_count: row.get(5)?,
                            category_name: None,
                        })
                    },
                )
                .optional()
                .map_err(|_| db_error())?;
            row.ok_or_else(not_found)
        }
        DictKind::Supplier => {
            let row = conn
                .query_row(
                    "SELECT s.id, s.name, s.created_at, s.contact_phone, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.supplier_id = s.id) FROM suppliers s WHERE s.id = ?1",
                    params![id],
                    |row| {
                        Ok(DictionaryRow {
                            id: row.get(0)?,
                            name: row.get(1)?,
                            created_at: row.get(2)?,
                            contact_phone: row.get(3)?,
                            usage_count: row.get(4)?,
                            category_name: None,
                            position: None,
                        })
                    },
                )
                .optional()
                .map_err(|_| db_error())?;
            row.ok_or_else(not_found)
        }
    }
}

pub fn list_dictionary(
    conn: &Connection,
    kind: DictKind,
    lang: Lang,
) -> Result<Vec<DictionaryRow>, AppError> {
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    let mut rows = match kind {
        DictKind::Category => {
            let mut stmt = conn
                .prepare(
                    "SELECT c.id, c.name, c.created_at, (SELECT COUNT(*) FROM items i WHERE i.category_id = c.id) FROM categories c",
                )
                .map_err(|_| db_error())?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        usage_count: row.get(3)?,
                        category_name: None,
                        position: None,
                        contact_phone: None,
                    })
                })
                .map_err(|_| db_error())?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| db_error())?
        }
        DictKind::Item => {
            let mut stmt = conn
                .prepare(
                    "SELECT i.id, i.name, i.created_at, c.name, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.item_id = i.id) FROM items i JOIN categories c ON c.id = i.category_id",
                )
                .map_err(|_| db_error())?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        category_name: Some(row.get(3)?),
                        usage_count: row.get(4)?,
                        position: None,
                        contact_phone: None,
                    })
                })
                .map_err(|_| db_error())?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| db_error())?
        }
        DictKind::Recipient => {
            let mut stmt = conn
                .prepare(
                    "SELECT r.id, r.name, r.created_at, r.position, r.contact_phone, (SELECT COUNT(*) FROM operations o WHERE o.recipient_id = r.id) FROM recipients r",
                )
                .map_err(|_| db_error())?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        position: row.get(3)?,
                        contact_phone: row.get(4)?,
                        usage_count: row.get(5)?,
                        category_name: None,
                    })
                })
                .map_err(|_| db_error())?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| db_error())?
        }
        DictKind::Supplier => {
            let mut stmt = conn
                .prepare(
                    "SELECT s.id, s.name, s.created_at, s.contact_phone, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.supplier_id = s.id) FROM suppliers s",
                )
                .map_err(|_| db_error())?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        contact_phone: row.get(3)?,
                        usage_count: row.get(4)?,
                        category_name: None,
                        position: None,
                    })
                })
                .map_err(|_| db_error())?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| db_error())?
        }
    };
    rows.sort_by(|a, b| az_compare(&a.name, &b.name));
    Ok(rows)
}

pub fn search_dictionary(
    conn: &Connection,
    kind: DictKind,
    query: &str,
    lang: Lang,
) -> Result<Vec<String>, AppError> {
    match kind {
        DictKind::Category | DictKind::Recipient => {}
        DictKind::Item | DictKind::Supplier => {
            return Err(AppError::validation_key(lang, Key::Validation));
        }
    }
    let query_key = normalize_key(query);
    let rows = list_dictionary(conn, kind, lang)?;
    let mut scored: Vec<(bool, i64, DictionaryRow)> = rows
        .into_iter()
        .filter_map(|row| {
            let key = normalize_key(&row.name);
            if key.contains(&query_key) {
                let prefix = key.starts_with(&query_key);
                Some((prefix, row.usage_count, row))
            } else {
                None
            }
        })
        .collect();
    scored.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.cmp(&a.1))
            .then_with(|| az_compare(&a.2.name, &b.2.name))
    });
    Ok(scored
        .into_iter()
        .take(20)
        .map(|(_, _, row)| row.name)
        .collect())
}

struct Ranked<T> {
    exact: bool,
    prefix: bool,
    usage: i64,
    name: String,
    value: T,
}

fn rank_and_limit<T>(entries: Vec<(String, i64, T)>, query_key: &str, limit: usize) -> Vec<T> {
    let mut scored: Vec<Ranked<T>> = entries
        .into_iter()
        .filter_map(|(name, usage, value)| {
            let key = normalize_key(&name);
            if !key.contains(query_key) {
                return None;
            }
            Some(Ranked {
                exact: key == query_key,
                prefix: key.starts_with(query_key),
                usage,
                name,
                value,
            })
        })
        .collect();
    scored.sort_by(|a, b| {
        b.exact
            .cmp(&a.exact)
            .then_with(|| b.prefix.cmp(&a.prefix))
            .then_with(|| b.usage.cmp(&a.usage))
            .then_with(|| az_compare(&a.name, &b.name))
    });
    scored
        .into_iter()
        .take(limit)
        .map(|entry| entry.value)
        .collect()
}

pub fn search_items(
    conn: &Connection,
    query: &str,
    lang: Lang,
) -> Result<Vec<ItemSuggestion>, AppError> {
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    let mut stmt = conn
        .prepare(
            "SELECT i.id, i.name, i.category_id, c.name, i.current_balance, s.name, s.contact_phone, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.item_id = i.id) \
             FROM items i \
             JOIN categories c ON c.id = i.category_id \
             LEFT JOIN suppliers s ON s.id = ( \
                 SELECT ol.supplier_id FROM operation_lines ol \
                 JOIN operations o ON o.id = ol.operation_id \
                 WHERE ol.item_id = i.id AND ol.supplier_id IS NOT NULL \
                 ORDER BY o.occurred_at DESC, o.id DESC LIMIT 1 \
             )",
        )
        .map_err(|_| db_error())?;
    let mapped = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, i64>(7)?,
                ItemSuggestion {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    category_id: row.get(2)?,
                    category_name: row.get(3)?,
                    current_balance: row.get(4)?,
                    last_supplier_name: row.get(5)?,
                    last_supplier_phone: row.get(6)?,
                },
            ))
        })
        .map_err(|_| db_error())?;
    let entries = mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| db_error())?;
    Ok(rank_and_limit(entries, &normalize_key(query), 20))
}

pub fn search_recipients(
    conn: &Connection,
    query: &str,
    lang: Lang,
) -> Result<Vec<RecipientSuggestion>, AppError> {
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.name, r.position, r.contact_phone, (SELECT COUNT(*) FROM operations o WHERE o.recipient_id = r.id) FROM recipients r",
        )
        .map_err(|_| db_error())?;
    let mapped = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, i64>(4)?,
                RecipientSuggestion {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    position: row.get(2)?,
                    contact_phone: row.get(3)?,
                },
            ))
        })
        .map_err(|_| db_error())?;
    let entries = mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| db_error())?;
    Ok(rank_and_limit(entries, &normalize_key(query), 20))
}

pub fn search_suppliers(
    conn: &Connection,
    query: &str,
    lang: Lang,
) -> Result<Vec<SupplierSuggestion>, AppError> {
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    let mut stmt = conn
        .prepare(
            "SELECT s.id, s.name, s.contact_phone, (SELECT COUNT(*) FROM operation_lines ol WHERE ol.supplier_id = s.id) FROM suppliers s",
        )
        .map_err(|_| db_error())?;
    let mapped = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, i64>(3)?,
                SupplierSuggestion {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    contact_phone: row.get(2)?,
                },
            ))
        })
        .map_err(|_| db_error())?;
    let entries = mapped
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| db_error())?;
    Ok(rank_and_limit(entries, &normalize_key(query), 20))
}

pub fn search_positions(
    conn: &Connection,
    query: &str,
    lang: Lang,
) -> Result<Vec<String>, AppError> {
    let db_error = || AppError::of(ErrorCode::DbError, lang);
    let mut stmt = conn
        .prepare("SELECT position FROM recipients WHERE position IS NOT NULL AND TRIM(position) <> '' ORDER BY id ASC")
        .map_err(|_| db_error())?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|_| db_error())?;
    let mut seen = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for row in rows {
        let position = row.map_err(|_| db_error())?;
        let key = normalize_key(&position);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        let display = position.clone();
        entries.push((position, 0i64, display));
    }
    Ok(rank_and_limit(entries, &normalize_key(query), 20))
}

fn apply_supplier_phone(
    conn: &Connection,
    id: i64,
    existing_phone: Option<String>,
    phone: Option<String>,
    lang: Lang,
) -> Result<Option<String>, AppError> {
    match phone {
        None => Ok(existing_phone),
        Some(value) if value.is_empty() => {
            conn.execute(
                "UPDATE suppliers SET contact_phone = NULL WHERE id = ?1",
                params![id],
            )
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            Ok(None)
        }
        Some(value) => {
            conn.execute(
                "UPDATE suppliers SET contact_phone = ?1 WHERE id = ?2",
                params![value, id],
            )
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            Ok(Some(value))
        }
    }
}

pub(crate) fn find_or_create_supplier(
    conn: &Connection,
    raw_name: &str,
    raw_phone: Option<&str>,
    lang: Lang,
) -> Result<(i64, String, Option<String>), AppError> {
    let display = validate_display_name(raw_name, 200, lang, Key::NameRequired)?;
    let phone = validate_phone_opt(raw_phone, lang)?;
    let key = normalize_key(&display);
    if let Some((id, name, existing_phone)) = conn
        .query_row(
            "SELECT id, name, contact_phone FROM suppliers WHERE name_norm = ?1",
            params![key],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
    {
        let resulting_phone = apply_supplier_phone(conn, id, existing_phone, phone.clone(), lang)?;
        return Ok((id, name, resulting_phone));
    }
    let resulting_phone = match phone.clone() {
        Some(value) if !value.is_empty() => Some(value),
        _ => None,
    };
    match conn.execute(
        "INSERT INTO suppliers (name, name_norm, contact_phone) VALUES (?1, ?2, ?3)",
        params![display, key, resulting_phone],
    ) {
        Ok(_) => Ok((conn.last_insert_rowid(), display, resulting_phone)),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => {
            let (id, name, existing_phone): (i64, String, Option<String>) = conn
                .query_row(
                    "SELECT id, name, contact_phone FROM suppliers WHERE name_norm = ?1",
                    params![key],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            let resulting_phone = apply_supplier_phone(conn, id, existing_phone, phone, lang)?;
            Ok((id, name, resulting_phone))
        }
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

fn apply_recipient_metadata(
    conn: &Connection,
    id: i64,
    existing_position: Option<String>,
    existing_phone: Option<String>,
    position_update: Option<Option<String>>,
    phone_update: Option<Option<String>>,
    lang: Lang,
) -> Result<(Option<String>, Option<String>), AppError> {
    let resulting_position = match position_update {
        None => existing_position,
        Some(value) => value,
    };
    let resulting_phone = match phone_update {
        None => existing_phone,
        Some(value) => value,
    };
    conn.execute(
        "UPDATE recipients SET position = ?1, contact_phone = ?2 WHERE id = ?3",
        params![resulting_position, resulting_phone, id],
    )
    .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    Ok((resulting_position, resulting_phone))
}

pub(crate) fn find_or_create_recipient(
    conn: &Connection,
    raw_name: &str,
    raw_position: Option<&str>,
    raw_phone: Option<&str>,
    lang: Lang,
) -> Result<(i64, String, Option<String>, Option<String>), AppError> {
    let display = validate_display_name(raw_name, 200, lang, Key::RecipientRequired)?;
    let key = normalize_key(&display);

    let position_update: Option<Option<String>> = match raw_position {
        None => None,
        Some(value) => {
            let normalized = normalize_display(value);
            if normalized.is_empty() {
                Some(None)
            } else {
                if normalized.chars().count() > 150 {
                    return Err(AppError::validation_key1(lang, Key::NameTooLong, 150));
                }
                Some(Some(normalized))
            }
        }
    };
    let phone_update: Option<Option<String>> = match validate_phone_opt(raw_phone, lang)? {
        None => None,
        Some(value) if value.is_empty() => Some(None),
        Some(value) => Some(Some(value)),
    };

    if let Some((id, name, existing_position, existing_phone)) = conn
        .query_row(
            "SELECT id, name, position, contact_phone FROM recipients WHERE name_norm = ?1",
            params![key],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
    {
        let (position, phone) = apply_recipient_metadata(
            conn,
            id,
            existing_position,
            existing_phone,
            position_update.clone(),
            phone_update.clone(),
            lang,
        )?;
        return Ok((id, name, position, phone));
    }

    let resulting_position = position_update.clone().flatten();
    let resulting_phone = phone_update.clone().flatten();
    match conn.execute(
        "INSERT INTO recipients (name, name_norm, position, contact_phone) VALUES (?1, ?2, ?3, ?4)",
        params![display, key, resulting_position, resulting_phone],
    ) {
        Ok(_) => Ok((
            conn.last_insert_rowid(),
            display,
            resulting_position,
            resulting_phone,
        )),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => {
            let (id, name, existing_position, existing_phone): (
                i64,
                String,
                Option<String>,
                Option<String>,
            ) = conn
                .query_row(
                    "SELECT id, name, position, contact_phone FROM recipients WHERE name_norm = ?1",
                    params![key],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            let (position, phone) = apply_recipient_metadata(
                conn,
                id,
                existing_position,
                existing_phone,
                position_update,
                phone_update,
                lang,
            )?;
            Ok((id, name, position, phone))
        }
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

pub fn rename_dictionary_entry(
    conn: &Connection,
    kind: DictKind,
    id: i64,
    name: &str,
    lang: Lang,
) -> Result<DictionaryRow, AppError> {
    let Some(table) = table_for(kind) else {
        return Err(AppError::validation_key(lang, Key::Validation));
    };
    let display = validate_display_name(name, max_len(kind), lang, empty_key(kind))?;
    let key = normalize_key(&display);
    let exists: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE id = ?1"),
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    if exists.is_none() {
        return Err(AppError::of(ErrorCode::NotFound, lang));
    }
    let duplicate: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE name_norm = ?1 AND id <> ?2"),
            params![key, id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    if duplicate.is_some() {
        return Err(AppError::of(ErrorCode::Duplicate, lang));
    }
    match conn.execute(
        &format!("UPDATE {table} SET name = ?1, name_norm = ?2 WHERE id = ?3"),
        params![display, key, id],
    ) {
        Ok(_) => fetch_row(conn, kind, id, lang),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => {
            Err(AppError::of(ErrorCode::Duplicate, lang))
        }
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

pub fn delete_dictionary_entry(
    conn: &Connection,
    kind: DictKind,
    id: i64,
    lang: Lang,
) -> Result<(), AppError> {
    let Some(table) = table_for(kind) else {
        return Err(AppError::validation_key(lang, Key::Validation));
    };
    let exists: Option<i64> = conn
        .query_row(
            &format!("SELECT id FROM {table} WHERE id = ?1"),
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    if exists.is_none() {
        return Err(AppError::of(ErrorCode::NotFound, lang));
    }
    match conn.execute(&format!("DELETE FROM {table} WHERE id = ?1"), params![id]) {
        Ok(_) => Ok(()),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => {
            let code = match kind {
                DictKind::Category => ErrorCode::CategoryInUse,
                DictKind::Recipient => ErrorCode::RecipientInUse,
                DictKind::Supplier => ErrorCode::SupplierInUse,
                DictKind::Item => return Err(AppError::validation_key(lang, Key::Validation)),
            };
            Err(AppError::of(code, lang))
        }
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

pub(crate) fn find_or_create_category(
    conn: &Connection,
    raw_name: &str,
    lang: Lang,
) -> Result<(i64, String), AppError> {
    let display = validate_display_name(raw_name, 150, lang, Key::CategoryRequired)?;
    let key = normalize_key(&display);
    if let Some(row) = conn
        .query_row(
            "SELECT id, name FROM categories WHERE name_norm = ?1",
            params![key],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
    {
        return Ok(row);
    }
    match conn.execute(
        "INSERT INTO categories (name, name_norm) VALUES (?1, ?2)",
        params![display, key],
    ) {
        Ok(_) => Ok((conn.last_insert_rowid(), display)),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => conn
            .query_row(
                "SELECT id, name FROM categories WHERE name_norm = ?1",
                params![key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| AppError::of(ErrorCode::DbError, lang)),
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_memory;

    #[test]
    fn dictionary_auto_creation_is_idempotent_and_usage_counts_work() {
        let conn = open_memory();
        let (c1, name1) = find_or_create_category(&conn, "  Journals ", Lang::En).unwrap();
        let (c2, name2) = find_or_create_category(&conn, "journals", Lang::En).unwrap();
        assert_eq!(c1, c2);
        assert_eq!(name1, "Journals");
        assert_eq!(name2, "Journals");
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 0)",
            params![c1],
        )
        .unwrap();
        let rows = list_dictionary(&conn, DictKind::Category, Lang::En).unwrap();
        assert_eq!(rows[0].usage_count, 1);
        let item_rows = list_dictionary(&conn, DictKind::Item, Lang::En).unwrap();
        assert_eq!(item_rows.len(), 1);
        assert_eq!(item_rows[0].name, "A5");
        assert_eq!(item_rows[0].category_name.as_deref(), Some("Journals"));

        let (r1, rname, position, phone) = find_or_create_recipient(
            &conn,
            "Marketing Dept",
            Some("Manager"),
            Some("0501234567"),
            Lang::En,
        )
        .unwrap();
        let (r2, rname2, _, _) =
            find_or_create_recipient(&conn, "marketing dept", None, None, Lang::En).unwrap();
        assert_eq!(r1, r2);
        assert_eq!(rname, "Marketing Dept");
        assert_eq!(rname2, "Marketing Dept");
        assert_eq!(position.as_deref(), Some("Manager"));
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
        conn.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('outflow', '2026-01-01T00:00:00', ?1, 'Marketing Dept')",
            params![r1],
        )
        .unwrap();
        let rows = list_dictionary(&conn, DictKind::Recipient, Lang::En).unwrap();
        assert_eq!(rows[0].usage_count, 1);
        assert_eq!(rows[0].position.as_deref(), Some("Manager"));
        assert_eq!(rows[0].contact_phone.as_deref(), Some("+994 50 123 45 67"));
    }

    #[test]
    fn metadata_null_versus_empty_semantics_work() {
        let conn = open_memory();
        let (id, _, position, phone) = find_or_create_recipient(
            &conn,
            "Marketing",
            Some("Manager"),
            Some("+994 50 123 45 67"),
            Lang::En,
        )
        .unwrap();
        assert_eq!(position.as_deref(), Some("Manager"));
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
        let (_, _, position, phone) =
            find_or_create_recipient(&conn, "Marketing", None, None, Lang::En).unwrap();
        assert_eq!(position.as_deref(), Some("Manager"));
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
        let (_, _, position, phone) =
            find_or_create_recipient(&conn, "Marketing", Some(""), Some(""), Lang::En).unwrap();
        assert_eq!(position, None);
        assert_eq!(phone, None);
        let row = fetch_row(&conn, DictKind::Recipient, id, Lang::En).unwrap();
        assert_eq!(row.position, None);
        assert_eq!(row.contact_phone, None);

        let (supplier_id, _, phone) =
            find_or_create_supplier(&conn, "PaperCo", Some("0501234567"), Lang::En).unwrap();
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
        let (_, _, phone) = find_or_create_supplier(&conn, "PaperCo", None, Lang::En).unwrap();
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
        let (_, _, phone) = find_or_create_supplier(&conn, "paperco", Some(""), Lang::En).unwrap();
        assert_eq!(phone, None);
        let row = fetch_row(&conn, DictKind::Supplier, supplier_id, Lang::En).unwrap();
        assert_eq!(row.contact_phone, None);
    }

    #[test]
    fn dictionary_search_prefix_usage_az_and_limit() {
        let conn = open_memory();
        let names = [
            "Qəzet",
            "Jurnal",
            "Jurnal A5",
            "Poster",
            "Broşur",
            "A5",
            "Çap",
        ];
        for name in names {
            find_or_create_category(&conn, name, Lang::En).unwrap();
        }
        let poster_id = list_dictionary(&conn, DictKind::Category, Lang::En)
            .unwrap()
            .into_iter()
            .find(|r| r.name == "Poster")
            .unwrap()
            .id;
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('P1', 'p1', ?1, 0)",
            params![poster_id],
        )
        .unwrap();
        let results = search_dictionary(&conn, DictKind::Category, "jur", Lang::En).unwrap();
        assert_eq!(results[0], "Jurnal");
        assert_eq!(results[1], "Jurnal A5");

        let all = search_dictionary(&conn, DictKind::Category, "   ", Lang::En).unwrap();
        assert_eq!(all.len(), 7);
        assert_eq!(all[0], "Poster");
        assert_eq!(
            search_dictionary(&conn, DictKind::Item, "a5", Lang::En)
                .unwrap_err()
                .code,
            "validation"
        );
        assert_eq!(
            search_dictionary(&conn, DictKind::Supplier, "paper", Lang::En)
                .unwrap_err()
                .code,
            "validation"
        );
    }

    #[test]
    fn dictionary_list_sorted_by_az_alphabet_and_search_caps_at_twenty() {
        let conn = open_memory();
        for i in 0..25 {
            find_or_create_category(&conn, &format!("Cat {i:02}"), Lang::En).unwrap();
        }
        let rows = list_dictionary(&conn, DictKind::Category, Lang::En).unwrap();
        assert_eq!(rows.len(), 25);
        assert_eq!(rows[0].name, "Cat 00");
        assert_eq!(rows[24].name, "Cat 24");
        let results = search_dictionary(&conn, DictKind::Category, "cat", Lang::En).unwrap();
        assert_eq!(results.len(), 20);
    }

    #[test]
    fn dictionary_rename_duplicate_case_only_and_not_found() {
        let conn = open_memory();
        let (a, _) = find_or_create_category(&conn, "Journals", Lang::En).unwrap();
        let (b, _) = find_or_create_category(&conn, "Posters", Lang::En).unwrap();
        let updated =
            rename_dictionary_entry(&conn, DictKind::Category, a, "JOURNALS", Lang::En).unwrap();
        assert_eq!(updated.name, "JOURNALS");
        let dup =
            rename_dictionary_entry(&conn, DictKind::Category, a, "posters", Lang::En).unwrap_err();
        assert_eq!(dup.code, "duplicate");
        let missing =
            rename_dictionary_entry(&conn, DictKind::Category, 9999, "X", Lang::En).unwrap_err();
        assert_eq!(missing.code, "not_found");
        let empty =
            rename_dictionary_entry(&conn, DictKind::Category, b, "   ", Lang::En).unwrap_err();
        assert_eq!(empty.code, "validation");
        assert_eq!(
            rename_dictionary_entry(&conn, DictKind::Item, a, "X", Lang::En)
                .unwrap_err()
                .code,
            "validation"
        );
        assert_eq!(
            delete_dictionary_entry(&conn, DictKind::Item, a, Lang::En)
                .unwrap_err()
                .code,
            "validation"
        );
    }

    #[test]
    fn dictionary_delete_guard_and_not_found() {
        let conn = open_memory();
        let (cat, _) = find_or_create_category(&conn, "Journals", Lang::En).unwrap();
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 0)",
            params![cat],
        )
        .unwrap();
        let blocked =
            delete_dictionary_entry(&conn, DictKind::Category, cat, Lang::En).unwrap_err();
        assert_eq!(blocked.code, "category_in_use");
        let missing =
            delete_dictionary_entry(&conn, DictKind::Category, 9999, Lang::En).unwrap_err();
        assert_eq!(missing.code, "not_found");

        let (recipient, _, _, _) =
            find_or_create_recipient(&conn, "Marketing", None, None, Lang::En).unwrap();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('outflow', '2026-01-01T00:00:00', ?1, 'Marketing')",
            params![recipient],
        )
        .unwrap();
        let blocked =
            delete_dictionary_entry(&conn, DictKind::Recipient, recipient, Lang::En).unwrap_err();
        assert_eq!(blocked.code, "recipient_in_use");

        let (supplier, _, _) = find_or_create_supplier(&conn, "PaperCo", None, Lang::En).unwrap();
        let item_id: i64 = conn
            .query_row("SELECT id FROM items WHERE name = 'A5'", [], |r| r.get(0))
            .unwrap();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at) VALUES ('inflow', '2026-01-01T00:00:00')",
            [],
        )
        .unwrap();
        let op_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, quantity) VALUES (?1, ?2, 'A5', 'Journals', ?3, 1)",
            params![op_id, item_id, supplier],
        )
        .unwrap();
        let blocked =
            delete_dictionary_entry(&conn, DictKind::Supplier, supplier, Lang::En).unwrap_err();
        assert_eq!(blocked.code, "supplier_in_use");

        let (unused, _) = find_or_create_category(&conn, "Unused", Lang::En).unwrap();
        delete_dictionary_entry(&conn, DictKind::Category, unused, Lang::En).unwrap();
        assert!(!list_dictionary(&conn, DictKind::Category, Lang::En)
            .unwrap()
            .iter()
            .any(|r| r.name == "Unused"));
    }

    #[test]
    fn structured_lookups_return_metadata_exact_match_and_positions() {
        let conn = open_memory();
        let (cat, _) = find_or_create_category(&conn, "Journals", Lang::En).unwrap();
        for i in 0..25 {
            conn.execute(
                "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES (?1, ?2, ?3, 0)",
                params![format!("A5 {i:02}"), format!("a5 {i:02}"), cat],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 7)",
            params![cat],
        )
        .unwrap();
        let item_id = conn.last_insert_rowid();
        let (supplier, _, _) =
            find_or_create_supplier(&conn, "PaperCo", Some("0501234567"), Lang::En).unwrap();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at) VALUES ('inflow', '2026-01-01T00:00:00')",
            [],
        )
        .unwrap();
        let old_op = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, quantity) VALUES (?1, ?2, 'A5', 'Journals', ?3, 1)",
            params![old_op, item_id, supplier],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at) VALUES ('inflow', '2026-02-01T00:00:00')",
            [],
        )
        .unwrap();
        let new_op = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, quantity) VALUES (?1, ?2, 'A5', 'Journals', ?3, 1)",
            params![new_op, item_id, supplier],
        )
        .unwrap();
        let items = search_items(&conn, "a5", Lang::En).unwrap();
        assert_eq!(items.len(), 20);
        assert_eq!(items[0].name, "A5");
        assert_eq!(items[0].category_id, cat);
        assert_eq!(items[0].current_balance, 7);
        assert_eq!(items[0].last_supplier_name.as_deref(), Some("PaperCo"));
        assert_eq!(
            items[0].last_supplier_phone.as_deref(),
            Some("+994 50 123 45 67")
        );

        let (rid, _, _, _) = find_or_create_recipient(
            &conn,
            "Marketing",
            Some("Manager"),
            Some("+994 55 987 65 43"),
            Lang::En,
        )
        .unwrap();
        let recipients = search_recipients(&conn, "market", Lang::En).unwrap();
        assert_eq!(recipients[0].id, rid);
        assert_eq!(recipients[0].position.as_deref(), Some("Manager"));
        let suppliers = search_suppliers(&conn, "paper", Lang::En).unwrap();
        assert_eq!(suppliers[0].name, "PaperCo");
        assert_eq!(
            suppliers[0].contact_phone.as_deref(),
            Some("+994 50 123 45 67")
        );

        find_or_create_recipient(&conn, "Second", Some("manager"), None, Lang::En).unwrap();
        find_or_create_recipient(&conn, "Third", Some("Courier"), None, Lang::En).unwrap();
        let positions = search_positions(&conn, "", Lang::En).unwrap();
        assert_eq!(
            positions,
            vec!["Courier".to_string(), "Manager".to_string()]
        );
        assert_eq!(
            search_positions(&conn, "man", Lang::En).unwrap(),
            vec!["Manager"]
        );
        let (second_id, _, _, _) =
            find_or_create_recipient(&conn, "Second", None, None, Lang::En).unwrap();
        // First Manager row exists; delete the Courier row to check removal from suggestions.
        let third_id: i64 = conn
            .query_row("SELECT id FROM recipients WHERE name = 'Third'", [], |r| {
                r.get(0)
            })
            .unwrap();
        delete_dictionary_entry(&conn, DictKind::Recipient, third_id, Lang::En).unwrap();
        assert_eq!(search_positions(&conn, "cour", Lang::En).unwrap().len(), 0);
        let _ = (second_id, recipients);
    }
}
