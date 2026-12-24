use crate::i18n::Lang;
use crate::models::{AppError, ErrorCode};
use crate::text::normalize_key;
use chrono::Local;
use rusqlite::{params, Connection, TransactionBehavior};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, RwLock};

pub const SCHEMA_VERSION: i64 = 2;
pub const BACKUP_KEEP: usize = 5;

const MIGRATION_1_TO_2: &str = r#"
CREATE TABLE suppliers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    contact_phone TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
ALTER TABLE recipients ADD COLUMN position TEXT;
ALTER TABLE recipients ADD COLUMN contact_phone TEXT;
ALTER TABLE operations ADD COLUMN recipient_position_snapshot TEXT;
ALTER TABLE operations ADD COLUMN recipient_phone_snapshot TEXT;
ALTER TABLE operation_lines ADD COLUMN supplier_id INTEGER REFERENCES suppliers(id) ON DELETE RESTRICT;
ALTER TABLE operation_lines ADD COLUMN supplier_name_snapshot TEXT;
ALTER TABLE operation_lines ADD COLUMN supplier_phone_snapshot TEXT;
CREATE INDEX idx_operation_lines_supplier_id ON operation_lines(supplier_id);
"#;

pub const MIGRATIONS: &[(i64, &str)] = &[(2, MIGRATION_1_TO_2)];

pub const SCHEMA_SQL: &str = r#"
CREATE TABLE categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE recipients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    position TEXT,
    contact_phone TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE suppliers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    contact_phone TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE RESTRICT,
    image_file TEXT,
    current_balance INTEGER NOT NULL DEFAULT 0 CHECK (current_balance >= 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);

CREATE TABLE operations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('inflow', 'outflow')),
    occurred_at TEXT NOT NULL,
    recipient_id INTEGER REFERENCES recipients(id) ON DELETE RESTRICT,
    recipient_name_snapshot TEXT,
    recipient_position_snapshot TEXT,
    recipient_phone_snapshot TEXT,
    note TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
    CHECK (kind = 'inflow' OR (recipient_id IS NOT NULL AND recipient_name_snapshot IS NOT NULL))
);

CREATE TABLE operation_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_id INTEGER NOT NULL REFERENCES operations(id) ON DELETE CASCADE,
    item_id INTEGER REFERENCES items(id) ON DELETE SET NULL,
    item_name_snapshot TEXT NOT NULL,
    category_name_snapshot TEXT NOT NULL,
    supplier_id INTEGER REFERENCES suppliers(id) ON DELETE RESTRICT,
    supplier_name_snapshot TEXT,
    supplier_phone_snapshot TEXT,
    quantity INTEGER NOT NULL CHECK (quantity > 0)
);

CREATE INDEX idx_items_category_id ON items(category_id);
CREATE INDEX idx_operations_occurred_at ON operations(occurred_at);
CREATE INDEX idx_operations_kind_occurred ON operations(kind, occurred_at);
CREATE INDEX idx_operations_recipient_id ON operations(recipient_id);
CREATE INDEX idx_operation_lines_operation_id ON operation_lines(operation_id);
CREATE INDEX idx_operation_lines_item_id ON operation_lines(item_id);
CREATE INDEX idx_operation_lines_supplier_id ON operation_lines(supplier_id);
"#;

#[derive(Debug, Clone)]
pub struct AppPaths {
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
}

impl AppPaths {
    pub fn images_dir(&self) -> PathBuf {
        self.data_dir.join("images")
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("rack.db")
    }
}

pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub lang: Arc<RwLock<Lang>>,
    pub paths: AppPaths,
}

pub fn now_local_iso() -> String {
    Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

pub fn apply_pragmas(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;",
    )?;
    let _journal: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    Ok(())
}

fn read_user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

fn has_user_tables(conn: &Connection) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
        [],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

pub fn open_database(db_path: &Path, lang: Lang) -> Result<Connection, AppError> {
    open_database_inner(db_path, lang, SCHEMA_VERSION, MIGRATIONS, false)
}

#[cfg(test)]
pub(crate) fn open_database_with_migrations(
    db_path: &Path,
    lang: Lang,
    target_version: i64,
    migrations: &[(i64, &str)],
) -> Result<Connection, AppError> {
    open_database_inner(db_path, lang, target_version, migrations, false)
}

#[cfg(test)]
pub(crate) fn open_database_with_failed_backup(
    db_path: &Path,
    lang: Lang,
    target_version: i64,
    migrations: &[(i64, &str)],
) -> Result<Connection, AppError> {
    open_database_inner(db_path, lang, target_version, migrations, true)
}

fn open_database_inner(
    db_path: &Path,
    lang: Lang,
    target_version: i64,
    migrations: &[(i64, &str)],
    fail_backup: bool,
) -> Result<Connection, AppError> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|_| AppError::of(ErrorCode::IoError, lang))?;
    }
    let mut conn = Connection::open(db_path).map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    // Read user_version before any PRAGMA that writes to the database file.
    let version = read_user_version(&conn).map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    if version > target_version {
        return Err(AppError::of(ErrorCode::SchemaFromFuture, lang));
    }

    apply_pragmas(&conn).map_err(|_| AppError::of(ErrorCode::DbError, lang))?;

    let has_tables = has_user_tables(&conn).map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    let mut current_version = version;

    if !has_tables {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        tx.execute_batch(SCHEMA_SQL)
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        tx.commit()
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        current_version = SCHEMA_VERSION;
    } else if current_version < target_version {
        check_quick_check(&conn, lang)?;
        if fail_backup {
            return Err(AppError::of(ErrorCode::IoError, lang));
        }
        let db_dir = db_path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        create_backup(&conn, db_dir, lang)?;
        apply_migrations(&mut conn, current_version, target_version, migrations, lang)?;
        current_version = target_version;
    }

    if current_version < target_version {
        return Err(AppError::of(ErrorCode::DbError, lang));
    }

    recompute_norms(&conn);
    Ok(conn)
}

pub fn check_quick_check(conn: &Connection, lang: Lang) -> Result<(), AppError> {
    let result: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    if result.eq_ignore_ascii_case("ok") {
        Ok(())
    } else {
        Err(AppError::of(ErrorCode::DbError, lang))
    }
}

fn apply_migrations(
    conn: &mut Connection,
    from_version: i64,
    target_version: i64,
    migrations: &[(i64, &str)],
    lang: Lang,
) -> Result<(), AppError> {
    let expected_count = (target_version - from_version).max(0);
    if expected_count == 0 {
        return Ok(());
    }
    let pending: Vec<(i64, &str)> = migrations
        .iter()
        .copied()
        .filter(|(step, _)| *step > from_version)
        .collect();
    // Validate ordering and contiguous increments before touching the database.
    let mut expected = from_version + 1;
    let mut count = 0usize;
    for (step, _) in &pending {
        if *step != expected {
            return Err(AppError::of(ErrorCode::DbError, lang));
        }
        expected += 1;
        count += 1;
    }
    if count as i64 != expected_count || expected - 1 != target_version {
        return Err(AppError::of(ErrorCode::DbError, lang));
    }

    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    for (expected, (step, sql)) in (from_version + 1..).zip(pending.iter()) {
        if *step != expected {
            return Err(AppError::of(ErrorCode::DbError, lang));
        }
        tx.execute_batch(sql)
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
        tx.pragma_update(None, "user_version", *step)
            .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    }
    tx.commit()
        .map_err(|_| AppError::of(ErrorCode::DbError, lang))?;
    Ok(())
}

pub fn backup_file_name(timestamp: &str) -> String {
    format!("rack.backup-{timestamp}.db")
}

pub fn unique_backup_path(dir: &Path, timestamp: &str) -> PathBuf {
    let base = dir.join(backup_file_name(timestamp));
    if !base.exists() {
        return base;
    }
    let mut index = 2u32;
    loop {
        let candidate = dir.join(format!("rack.backup-{timestamp}-{index}.db"));
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

pub fn create_backup(conn: &Connection, dir: &Path, lang: Lang) -> Result<String, AppError> {
    fs::create_dir_all(dir).map_err(|_| AppError::of(ErrorCode::IoError, lang))?;
    let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
    let path = unique_backup_path(dir, &timestamp);
    let escaped = path.to_string_lossy().replace('\'', "''");
    conn.execute_batch(&format!("VACUUM INTO '{escaped}'"))
        .map_err(|_| AppError::of(ErrorCode::IoError, lang))?;
    prune_backups(dir, BACKUP_KEEP);
    Ok(path.to_string_lossy().to_string())
}

pub fn prune_backups(dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut backups: Vec<(String, PathBuf)> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("rack.backup-") && name.ends_with(".db") {
                Some((name, entry.path()))
            } else {
                None
            }
        })
        .collect();
    backups.sort_by(|a, b| a.0.cmp(&b.0));
    if backups.len() > keep {
        for (_, path) in backups.into_iter().take(backups_len_for_removal(dir, keep)) {
            let _ = fs::remove_file(path);
        }
    }
}

fn backups_len_for_removal(dir: &Path, keep: usize) -> usize {
    let count = fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    let name = entry.file_name().to_string_lossy().to_string();
                    name.starts_with("rack.backup-") && name.ends_with(".db")
                })
                .count()
        })
        .unwrap_or(keep);
    count.saturating_sub(keep)
}

pub fn recompute_norms(conn: &Connection) {
    for table in ["categories", "recipients", "suppliers", "items"] {
        let mut stmt = match conn.prepare(&format!(
            "SELECT id, name, name_norm FROM {table} ORDER BY id"
        )) {
            Ok(stmt) => stmt,
            Err(_) => continue,
        };
        let rows: Vec<(i64, String, String)> = match stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .and_then(|mapped| mapped.collect::<Result<Vec<_>, _>>())
        {
            Ok(rows) => rows,
            Err(_) => continue,
        };
        drop(stmt);
        for (id, name, current_norm) in rows {
            let next_norm = normalize_key(&name);
            if next_norm != current_norm {
                let _ = conn.execute(
                    &format!("UPDATE {table} SET name_norm = ?1 WHERE id = ?2"),
                    params![next_norm, id],
                );
            }
        }
    }
}

#[cfg(test)]
pub fn open_memory() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    apply_pragmas(&conn).unwrap();
    conn.execute_batch(SCHEMA_SQL).unwrap();
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
        .unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::temp_test_dir;

    const V1_SCHEMA_SQL: &str = r#"
CREATE TABLE categories (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE recipients (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    name_norm TEXT NOT NULL UNIQUE,
    category_id INTEGER NOT NULL REFERENCES categories(id) ON DELETE RESTRICT,
    image_file TEXT,
    current_balance INTEGER NOT NULL DEFAULT 0 CHECK (current_balance >= 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime'))
);
CREATE TABLE operations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL CHECK (kind IN ('inflow', 'outflow')),
    occurred_at TEXT NOT NULL,
    recipient_id INTEGER REFERENCES recipients(id) ON DELETE RESTRICT,
    recipient_name_snapshot TEXT,
    note TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%S', 'now', 'localtime')),
    CHECK (kind = 'inflow' OR (recipient_id IS NOT NULL AND recipient_name_snapshot IS NOT NULL))
);
CREATE TABLE operation_lines (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    operation_id INTEGER NOT NULL REFERENCES operations(id) ON DELETE CASCADE,
    item_id INTEGER REFERENCES items(id) ON DELETE SET NULL,
    item_name_snapshot TEXT NOT NULL,
    category_name_snapshot TEXT NOT NULL,
    quantity INTEGER NOT NULL CHECK (quantity > 0)
);
CREATE INDEX idx_items_category_id ON items(category_id);
CREATE INDEX idx_operations_occurred_at ON operations(occurred_at);
CREATE INDEX idx_operations_kind_occurred ON operations(kind, occurred_at);
CREATE INDEX idx_operations_recipient_id ON operations(recipient_id);
CREATE INDEX idx_operation_lines_operation_id ON operation_lines(operation_id);
CREATE INDEX idx_operation_lines_item_id ON operation_lines(item_id);
"#;

    fn create_version_one_db(db_path: &Path) {
        let conn = Connection::open(db_path).unwrap();
        apply_pragmas(&conn).unwrap();
        conn.execute_batch(V1_SCHEMA_SQL).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
    }

    #[test]
    fn schema_creates_tables_and_indexes_and_pragmas() {
        let conn = open_memory();
        let tables: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        assert_eq!(
            tables,
            vec![
                "categories",
                "items",
                "operation_lines",
                "operations",
                "recipients",
                "suppliers"
            ]
        );
        let indexes: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(indexes, 7);
        let foreign_keys: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(foreign_keys, 1);
        let version = read_user_version(&conn).unwrap();
        assert_eq!(version, SCHEMA_VERSION);
    }

    #[test]
    fn schema_v2_party_metadata_and_supplier_restrict() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO suppliers (name, name_norm, contact_phone) VALUES ('PaperCo', 'paperco', '+994 50 123 45 67')",
            [],
        )
        .unwrap();
        let supplier_id = conn.last_insert_rowid();
        assert!(conn
            .execute(
                "INSERT INTO suppliers (name, name_norm) VALUES ('paperco', 'paperco')",
                [],
            )
            .is_err());
        conn.execute(
            "INSERT INTO recipients (name, name_norm) VALUES ('Marketing', 'marketing')",
            [],
        )
        .unwrap();
        let recipient_id = conn.last_insert_rowid();
        let (position, phone): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT position, contact_phone FROM recipients WHERE id = ?1",
                params![recipient_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(position, None);
        assert_eq!(phone, None);
        conn.execute(
            "INSERT INTO categories (name, name_norm) VALUES ('Journals', 'journals')",
            [],
        )
        .unwrap();
        let category_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 1)",
            params![category_id],
        )
        .unwrap();
        let item_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at) VALUES ('inflow', '2026-01-01T00:00:00')",
            [],
        )
        .unwrap();
        let op_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, supplier_id, supplier_name_snapshot, supplier_phone_snapshot, quantity) VALUES (?1, ?2, 'A5', 'Journals', ?3, 'PaperCo', '+994 50 123 45 67', 1)",
            params![op_id, item_id, supplier_id],
        )
        .unwrap();
        assert!(conn
            .execute("DELETE FROM suppliers WHERE id = ?1", params![supplier_id])
            .is_err());
        let (name, phone): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT supplier_name_snapshot, supplier_phone_snapshot FROM operation_lines WHERE operation_id = ?1",
                params![op_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(name.as_deref(), Some("PaperCo"));
        assert_eq!(phone.as_deref(), Some("+994 50 123 45 67"));
    }

    #[test]
    fn version_one_database_migrates_to_version_two_and_keeps_data() {
        let dir = temp_test_dir("db-migrate-v2");
        let db_path = dir.join("rack.db");
        create_version_one_db(&db_path);
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute(
                "INSERT INTO categories (name, name_norm) VALUES ('Journals', 'journals')",
                [],
            )
            .unwrap();
            let category_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO recipients (name, name_norm) VALUES ('Marketing', 'marketing')",
                [],
            )
            .unwrap();
            let recipient_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 4)",
                params![category_id],
            )
            .unwrap();
            let item_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('outflow', '2026-01-02T10:00:00', ?1, 'Marketing')",
                params![recipient_id],
            )
            .unwrap();
            let op_id = conn.last_insert_rowid();
            conn.execute(
                "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity) VALUES (?1, ?2, 'A5', 'Journals', 2)",
                params![op_id, item_id],
            )
            .unwrap();
        }
        let conn = open_database(&db_path, Lang::En).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), 2);
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name = 'suppliers'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 1);
        let (position, phone): (Option<String>, Option<String>) = conn
            .query_row(
                "SELECT position, contact_phone FROM recipients WHERE name = 'Marketing'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(position, None);
        assert_eq!(phone, None);
        let (item_name, category_name, quantity): (String, String, i64) = conn
            .query_row(
                "SELECT item_name_snapshot, category_name_snapshot, quantity FROM operation_lines WHERE operation_id = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(item_name, "A5");
        assert_eq!(category_name, "Journals");
        assert_eq!(quantity, 2);
        let backups = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("rack.backup-"))
            .count();
        assert_eq!(backups, 1);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn file_database_uses_wal_and_foreign_keys() {
        let dir = temp_test_dir("db-wal");
        let db_path = dir.join("rack.db");
        let conn = open_database(&db_path, Lang::En).unwrap();
        let journal: String = conn
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(journal.to_lowercase(), "wal");
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn schema_constraints_reject_invalid_data() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO categories (name, name_norm) VALUES ('Journals', 'journals')",
            [],
        )
        .unwrap();
        let cat_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 0)",
            params![cat_id],
        )
        .unwrap();
        assert!(conn
            .execute("UPDATE items SET current_balance = -1", [])
            .is_err());
        let err = conn
            .execute(
                "INSERT INTO operations (kind, occurred_at) VALUES ('outflow', '2026-01-01T00:00:00')",
                [],
            )
            .unwrap_err();
        assert!(err.to_string().contains("CHECK"));
        assert!(conn
            .execute(
                "INSERT INTO operations (kind, occurred_at, recipient_id, recipient_name_snapshot) VALUES ('inflow', '2026-01-01T00:00:00', 1, 'X')",
                [],
            )
            .is_err());
    }

    #[test]
    fn deleting_operation_cascades_lines_and_item_delete_preserves_snapshots() {
        let conn = open_memory();
        conn.execute(
            "INSERT INTO categories (name, name_norm) VALUES ('Journals', 'journals')",
            [],
        )
        .unwrap();
        let cat_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO items (name, name_norm, category_id, current_balance) VALUES ('A5', 'a5', ?1, 10)",
            params![cat_id],
        )
        .unwrap();
        let item_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operations (kind, occurred_at) VALUES ('inflow', '2026-01-01T00:00:00')",
            [],
        )
        .unwrap();
        let op_id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO operation_lines (operation_id, item_id, item_name_snapshot, category_name_snapshot, quantity) VALUES (?1, ?2, 'A5', 'Journals', 10)",
            params![op_id, item_id],
        )
        .unwrap();
        conn.execute("DELETE FROM items WHERE id = ?1", params![item_id])
            .unwrap();
        let (line_item, name, category): (Option<i64>, String, String) = conn
            .query_row(
                "SELECT item_id, item_name_snapshot, category_name_snapshot FROM operation_lines WHERE operation_id = ?1",
                params![op_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(line_item, None);
        assert_eq!(name, "A5");
        assert_eq!(category, "Journals");
        conn.execute("DELETE FROM operations WHERE id = ?1", params![op_id])
            .unwrap();
        let lines: i64 = conn
            .query_row("SELECT COUNT(*) FROM operation_lines", [], |row| row.get(0))
            .unwrap();
        assert_eq!(lines, 0);
    }

    #[test]
    fn future_schema_is_refused_without_modifying_file() {
        let dir = temp_test_dir("db-future");
        let db_path = dir.join("rack.db");
        {
            let conn = open_database(&db_path, Lang::En).unwrap();
            conn.pragma_update(None, "user_version", 99).unwrap();
        }
        let before = fs::read(&db_path).unwrap();
        let err = open_database(&db_path, Lang::En).unwrap_err();
        assert_eq!(err.code, "schema_from_future");
        let after = fs::read(&db_path).unwrap();
        assert_eq!(before, after);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn migration_creates_backup_and_applies_steps_in_order() {
        let dir = temp_test_dir("db-migrate");
        let db_path = dir.join("rack.db");
        create_version_one_db(&db_path);
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute(
                "INSERT INTO categories (name, name_norm) VALUES ('A', 'a')",
                [],
            )
            .unwrap();
        }
        let migrations = [
            (2, "CREATE TABLE step_two (id INTEGER PRIMARY KEY);"),
            (3, "CREATE TABLE step_three (id INTEGER PRIMARY KEY);"),
        ];
        let conn = open_database_with_migrations(&db_path, Lang::En, 3, &migrations).unwrap();
        let version = read_user_version(&conn).unwrap();
        assert_eq!(version, 3);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name IN ('step_two','step_three')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);
        let backups: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.starts_with("rack.backup-"))
            .collect();
        assert_eq!(backups.len(), 1);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn migration_skips_steps_at_or_below_current_version() {
        let dir = temp_test_dir("db-migrate-baseline");
        let db_path = dir.join("rack.db");
        drop(open_database(&db_path, Lang::En).unwrap());
        let migrations = [
            (2, "CREATE TABLE skipped_step_two (id INTEGER PRIMARY KEY);"),
            (
                3,
                "CREATE TABLE applied_step_three (id INTEGER PRIMARY KEY);",
            ),
        ];
        let conn = open_database_with_migrations(&db_path, Lang::En, 3, &migrations).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), 3);
        let applied: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='applied_step_three'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let skipped: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='skipped_step_two'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(applied, 1);
        assert_eq!(skipped, 0);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn migration_gap_or_failed_step_rolls_back_everything() {
        let dir = temp_test_dir("db-migrate-gap");
        let db_path = dir.join("rack.db");
        create_version_one_db(&db_path);
        let gap = open_database_with_migrations(
            &db_path,
            Lang::En,
            3,
            &[(2, "CREATE TABLE a (x INTEGER);")],
        );
        assert!(gap.is_err());
        {
            let conn = Connection::open(&db_path).unwrap();
            assert_eq!(read_user_version(&conn).unwrap(), 1);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = 'a'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 0);
        }
        let failed = open_database_with_migrations(
            &db_path,
            Lang::En,
            3,
            &[
                (2, "CREATE TABLE step_two (id INTEGER PRIMARY KEY);"),
                (3, "THIS IS NOT SQL;"),
            ],
        );
        assert!(failed.is_err());
        let conn = Connection::open(&db_path).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), 1);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'step_two'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn backup_naming_collisions_and_pruning_keep_five() {
        let dir = temp_test_dir("db-backups");
        fs::create_dir_all(&dir).unwrap();
        let p1 = unique_backup_path(&dir, "2026-01-01_10-00-00");
        fs::write(&p1, b"x").unwrap();
        let p2 = unique_backup_path(&dir, "2026-01-01_10-00-00");
        assert_ne!(p1, p2);
        assert!(p2.to_string_lossy().contains("-2.db"));
        fs::write(&p2, b"x").unwrap();
        for day in 1..=6 {
            let name = format!("rack.backup-2026-01-0{day}_09-00-00.db");
            fs::write(dir.join(name), b"x").unwrap();
        }
        prune_backups(&dir, 5);
        let remaining = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("rack.backup-"))
            .count();
        assert_eq!(remaining, 5);
        let oldest_exists = dir.join("rack.backup-2026-01-01_09-00-00.db").exists();
        assert!(!oldest_exists);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn create_backup_and_recompute_norms_are_idempotent() {
        let dir = temp_test_dir("db-backup-norm");
        let conn = open_memory();
        conn.execute(
            "INSERT INTO categories (name, name_norm) VALUES ('Jurnal', 'jurnal')",
            [],
        )
        .unwrap();
        // Stale manually inserted norm should be recomputed, and duplicate norm conflicts skipped.
        conn.execute(
            "INSERT INTO recipients (name, name_norm) VALUES ('İSTANBUL', 'stale')",
            [],
        )
        .unwrap();
        recompute_norms(&conn);
        let norm: String = conn
            .query_row(
                "SELECT name_norm FROM recipients WHERE name = 'İSTANBUL'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(norm, "istanbul");
        recompute_norms(&conn);
        let norm2: String = conn
            .query_row(
                "SELECT name_norm FROM recipients WHERE name = 'İSTANBUL'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(norm2, "istanbul");
        let path = create_backup(&conn, &dir, Lang::En).unwrap();
        assert!(Path::new(&path).exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn backup_failure_aborts_migration() {
        let dir = temp_test_dir("db-backup-fail");
        let db_path = dir.join("rack.db");
        create_version_one_db(&db_path);
        let err = open_database_with_failed_backup(
            &db_path,
            Lang::En,
            2,
            &[(2, "CREATE TABLE migrated (x INTEGER);")],
        )
        .unwrap_err();
        assert_eq!(err.code, "io_error");
        let conn = Connection::open(&db_path).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), 1);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'migrated'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn quick_check_failure_aborts_migration() {
        let dir = temp_test_dir("db-quick-check-fail");
        let db_path = dir.join("rack.db");
        create_version_one_db(&db_path);
        {
            let conn = Connection::open(&db_path).unwrap();
            conn.execute_batch("BEGIN;").unwrap();
            for i in 0..400 {
                conn.execute(
                    "INSERT INTO categories (name, name_norm) VALUES (?1, ?2)",
                    params![format!("Cat {i}"), format!("cat {i}")],
                )
                .unwrap();
            }
            conn.execute_batch("COMMIT;").unwrap();
        }
        let mut bytes = fs::read(&db_path).unwrap();
        assert!(bytes.len() > 4608, "database should span multiple pages");
        for byte in &mut bytes[4096..4608] {
            *byte = 0xFF;
        }
        fs::write(&db_path, &bytes).unwrap();
        let result = open_database_with_migrations(
            &db_path,
            Lang::En,
            2,
            &[(2, "CREATE TABLE migrated (x INTEGER);")],
        );
        assert!(result.is_err());
        let conn = Connection::open(&db_path).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), 1);
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'migrated'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn fresh_schema_creation_rolls_back_partial_tables_and_reopens() {
        let dir = temp_test_dir("db-atomic-schema");
        let db_path = dir.join("rack.db");
        {
            let conn = Connection::open(&db_path).unwrap();
            apply_pragmas(&conn).unwrap();
            conn.execute("CREATE VIEW suppliers AS SELECT 1", [])
                .unwrap();
            assert!(!has_user_tables(&conn).unwrap());
        }
        let err = open_database(&db_path, Lang::En).unwrap_err();
        assert_eq!(err.code, "db_error");
        {
            let conn = Connection::open(&db_path).unwrap();
            assert!(!has_user_tables(&conn).unwrap());
            assert_eq!(read_user_version(&conn).unwrap(), 0);
            conn.execute("DROP VIEW suppliers", []).unwrap();
        }
        let conn = open_database(&db_path, Lang::En).unwrap();
        assert_eq!(read_user_version(&conn).unwrap(), SCHEMA_VERSION);
        assert!(has_user_tables(&conn).unwrap());
        let supplier_table: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'suppliers'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(supplier_table, 1);
        drop(conn);
        let _ = fs::remove_dir_all(dir);
    }
}
