use crate::i18n::{Key, Lang};
use crate::models::{AppError, DictKind, DictionaryRow, ErrorCode};
use crate::text::{az_compare, normalize_key, validate_display_name};
use rusqlite::{params, Connection, ErrorCode as SqliteErrorCode};

fn table_for(kind: DictKind) -> &'static str {
    match kind {
        DictKind::Category => "categories",
        DictKind::Recipient => "recipients",
    }
}

fn max_len(kind: DictKind) -> usize {
    match kind {
        DictKind::Category => 150,
        DictKind::Recipient => 200,
    }
}

fn empty_key(kind: DictKind) -> Key {
    match kind {
        DictKind::Category => Key::CategoryRequired,
        DictKind::Recipient => Key::RecipientRequired,
    }
}

pub fn usage_count(conn: &Connection, kind: DictKind, id: i64) -> Result<i64, AppError> {
    let sql = match kind {
        DictKind::Category => "SELECT COUNT(*) FROM items WHERE category_id = ?1",
        DictKind::Recipient => "SELECT COUNT(*) FROM operations WHERE recipient_id = ?1",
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
    let table = table_for(kind);
    let sql = format!("SELECT id, name, created_at FROM {table} WHERE id = ?1");
    let (id, name, created_at): (i64, String, String) = conn
        .query_row(&sql, params![id], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .map_err(|err| match err {
            rusqlite::Error::QueryReturnedNoRows => AppError::of(ErrorCode::NotFound, lang),
            _ => AppError::of(ErrorCode::DbError, lang),
        })?;
    let usage_count = conn
        .query_row(
            match kind {
                DictKind::Category => "SELECT COUNT(*) FROM items WHERE category_id = ?1",
                DictKind::Recipient => "SELECT COUNT(*) FROM operations WHERE recipient_id = ?1",
            },
            params![id],
            |row| row.get(0),
        )
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    Ok(DictionaryRow {
        id,
        name,
        usage_count,
        created_at,
    })
}

pub fn list_dictionary(
    conn: &Connection,
    kind: DictKind,
    lang: Lang,
) -> Result<Vec<DictionaryRow>, AppError> {
    let rows = match kind {
        DictKind::Category => {
            let mut stmt = conn
                .prepare(
                    "SELECT c.id, c.name, c.created_at, (SELECT COUNT(*) FROM items i WHERE i.category_id = c.id) FROM categories c",
                )
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        usage_count: row.get(3)?,
                    })
                })
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
        }
        DictKind::Recipient => {
            let mut stmt = conn
                .prepare(
                    "SELECT r.id, r.name, r.created_at, (SELECT COUNT(*) FROM operations o WHERE o.recipient_id = r.id) FROM recipients r",
                )
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            let mapped = stmt
                .query_map([], |row| {
                    Ok(DictionaryRow {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        created_at: row.get(2)?,
                        usage_count: row.get(3)?,
                    })
                })
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
            mapped
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
        }
    };
    let mut rows = rows;
    rows.sort_by(|a, b| az_compare(&a.name, &b.name));
    Ok(rows)
}

pub fn search_dictionary(
    conn: &Connection,
    kind: DictKind,
    query: &str,
    lang: Lang,
) -> Result<Vec<String>, AppError> {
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

pub fn rename_dictionary_entry(
    conn: &Connection,
    kind: DictKind,
    id: i64,
    name: &str,
    lang: Lang,
) -> Result<DictionaryRow, AppError> {
    let display = validate_display_name(name, max_len(kind), lang, empty_key(kind))?;
    let key = normalize_key(&display);
    let table = table_for(kind);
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
    let table = table_for(kind);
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

pub(crate) fn find_or_create_recipient(
    conn: &Connection,
    raw_name: &str,
    lang: Lang,
) -> Result<(i64, String), AppError> {
    let display = validate_display_name(raw_name, 200, lang, Key::RecipientRequired)?;
    let key = normalize_key(&display);
    if let Some(row) = conn
        .query_row(
            "SELECT id, name FROM recipients WHERE name_norm = ?1",
            params![key],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?
    {
        return Ok(row);
    }
    match conn.execute(
        "INSERT INTO recipients (name, name_norm) VALUES (?1, ?2)",
        params![display, key],
    ) {
        Ok(_) => Ok((conn.last_insert_rowid(), display)),
        Err(err) if err.sqlite_error_code() == Some(SqliteErrorCode::ConstraintViolation) => conn
            .query_row(
                "SELECT id, name FROM recipients WHERE name_norm = ?1",
                params![key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(|_| AppError::of(ErrorCode::DbError, lang)),
        Err(_) => Err(AppError::of(ErrorCode::DbError, lang)),
    }
}

use rusqlite::OptionalExtension;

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

        let (r1, rname) = find_or_create_recipient(&conn, "Marketing Dept", Lang::En).unwrap();
        let (r2, _) = find_or_create_recipient(&conn, "marketing dept", Lang::En).unwrap();
        assert_eq!(r1, r2);
        assert_eq!(rname, "Marketing Dept");
        conn.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('outflow', '2026-01-01T00:00:00', ?1, 'Marketing Dept')",
            params![r1],
        )
        .unwrap();
        let rows = list_dictionary(&conn, DictKind::Recipient, Lang::En).unwrap();
        assert_eq!(rows[0].usage_count, 1);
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
        // Add usage to make "Poster" more used but non-prefix for query "jur".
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
        // All empty query matches are prefix matches; Poster with usage 1 leads.
        assert_eq!(all[0], "Poster");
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

        let (recipient, _) = find_or_create_recipient(&conn, "Marketing", Lang::En).unwrap();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('outflow', '2026-01-01T00:00:00', ?1, 'Marketing')",
            params![recipient],
        )
        .unwrap();
        let blocked =
            delete_dictionary_entry(&conn, DictKind::Recipient, recipient, Lang::En).unwrap_err();
        assert_eq!(blocked.code, "recipient_in_use");

        let (unused, _) = find_or_create_category(&conn, "Unused", Lang::En).unwrap();
        delete_dictionary_entry(&conn, DictKind::Category, unused, Lang::En).unwrap();
        assert!(!list_dictionary(&conn, DictKind::Category, Lang::En)
            .unwrap()
            .iter()
            .any(|r| r.name == "Unused"));
    }
}
