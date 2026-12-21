use rusqlite::{params, Connection, OpenFlags, Result};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// How the live database was opened.
pub const MODE_READ_WRITE: &str = "read-write";
pub const MODE_READ_ONLY: &str = "read-only";
pub const MODE_UNREADABLE: &str = "unreadable";

pub const VIEW_ONLY_WRITE_ERROR: &str = "Promas is in View-Only mode because the database is read-only. Click Retry once syncing finishes to make changes.";
pub const UNREADABLE_WRITE_ERROR: &str = "Promas cannot change data because the database cannot be read. Use Retry or Change Database on the recovery screen.";
pub const UNREADABLE_READ_ERROR: &str = "Promas cannot read the database. Use Retry or Change Database on the recovery screen.";

const BUSY_TIMEOUT: Duration = Duration::from_millis(4000);
const STARTUP_ATTEMPTS: u32 = 5;
const STARTUP_BACKOFF_MS: [u64; 4] = [200, 400, 700, 1000];

/// Live SQLite handle plus the mode the UI and write-guard consult.
pub struct DbState {
    pub conn: Mutex<Connection>,
    pub status: Mutex<DbStatus>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DbStatus {
    pub mode: String,
    pub db_path: String,
    pub reason: String,
}

impl DbStatus {
    pub fn read_write(path: &Path) -> Self {
        Self {
            mode: MODE_READ_WRITE.into(),
            db_path: path.display().to_string(),
            reason: String::new(),
        }
    }

    pub fn read_only(path: &Path, reason: impl Into<String>) -> Self {
        Self {
            mode: MODE_READ_ONLY.into(),
            db_path: path.display().to_string(),
            reason: reason.into(),
        }
    }

    pub fn unreadable(path: &Path, reason: impl Into<String>) -> Self {
        Self {
            mode: MODE_UNREADABLE.into(),
            db_path: path.display().to_string(),
            reason: reason.into(),
        }
    }
}

impl DbState {
    pub fn from_open(conn: Connection, status: DbStatus) -> Self {
        Self {
            conn: Mutex::new(conn),
            status: Mutex::new(status),
        }
    }

    pub fn snapshot_status(&self) -> Result<DbStatus, String> {
        self.status
            .lock()
            .map(|g| g.clone())
            .map_err(|e| e.to_string())
    }

    pub fn replace_open(&self, conn: Connection, status: DbStatus) -> Result<(), String> {
        {
            let mut slot = self.conn.lock().map_err(|e| e.to_string())?;
            *slot = conn;
        }
        {
            let mut slot = self.status.lock().map_err(|e| e.to_string())?;
            *slot = status;
        }
        Ok(())
    }
}

const DB_LOCATION_FILE: &str = "db_location.txt";
const DEFAULT_DB_NAME: &str = "promas.db";

/// Open the configured database. Never returns Err: a read-only file becomes
/// View-Only, and a missing/corrupt file becomes Unreadable so the window
/// can still open.
pub fn init_db(app: &AppHandle) -> DbState {
    match resolve_db_path(app) {
        Ok(db_path) => {
            if let Some(parent) = db_path.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    log::warn!(
                        target: "promas::db",
                        "create data dir {}: {e}",
                        parent.display()
                    );
                }
            }
            open_database_state(&db_path)
        }
        Err(e) => {
            log::error!(target: "promas::db", "resolve db path failed: {e}");
            unreadable_state(Path::new(""), e)
        }
    }
}

pub fn require_writable(state: &DbState) -> Result<(), String> {
    let status = state.snapshot_status()?;
    match status.mode.as_str() {
        MODE_READ_WRITE => Ok(()),
        MODE_READ_ONLY => Err(VIEW_ONLY_WRITE_ERROR.into()),
        _ => Err(UNREADABLE_WRITE_ERROR.into()),
    }
}

pub fn require_readable(state: &DbState) -> Result<(), String> {
    let status = state.snapshot_status()?;
    if status.mode == MODE_UNREADABLE {
        Err(UNREADABLE_READ_ERROR.into())
    } else {
        Ok(())
    }
}

/// Validate / normalize a user-chosen database file path (not a folder).
pub fn normalize_db_file_path(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Database path is empty.".into());
    }
    let mut new_path = PathBuf::from(trimmed);
    if new_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.is_empty() || n == "." || n == "..")
        .unwrap_or(true)
    {
        return Err("Choose a database file name (not a folder).".into());
    }
    // Reject existing directories before appending a default extension.
    if new_path.is_dir() {
        return Err(format!(
            "Path is a folder; choose a .db file: {}",
            new_path.display()
        ));
    }
    if new_path.extension().is_none() {
        new_path.set_extension("db");
    }
    Ok(new_path)
}

pub fn ensure_db_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("create database folder: {e}"))?;
        }
    }
    Ok(())
}

/// Persist chosen DB path under a config directory (`db_location.txt`).
pub fn persist_db_location(config_dir: &Path, db_path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(config_dir).map_err(|e| format!("create data dir: {e}"))?;
    let config = config_dir.join(DB_LOCATION_FILE);
    std::fs::write(&config, db_path.display().to_string())
        .map_err(|e| format!("save db location: {e}"))
}

/// Read persisted DB path from a config directory, if present.
pub fn load_persisted_db_location(config_dir: &Path) -> Option<PathBuf> {
    let config = config_dir.join(DB_LOCATION_FILE);
    if !config.exists() {
        return None;
    }
    let raw = std::fs::read_to_string(&config).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// Replace `current` with a copy of `source` (keeps `.db.bak` safety copy).
pub fn import_replace_database(current: &Path, source: &Path) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("Not a file: {}", source.display()));
    }
    if source == current {
        return Err("Source path is the same as the current database.".into());
    }
    if let Some(parent) = current.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create db dir: {e}"))?;
    }
    if current.exists() {
        let bak = current.with_extension("db.bak");
        let _ = std::fs::copy(current, &bak);
    }
    std::fs::copy(source, current).map_err(|e| format!("import database: {e}"))?;
    let wal = PathBuf::from(format!("{}-wal", current.display()));
    let shm = PathBuf::from(format!("{}-shm", current.display()));
    let _ = std::fs::remove_file(&wal);
    let _ = std::fs::remove_file(&shm);
    Ok(())
}

/// Returns the configured database file path (custom location or default app-data path).
pub fn resolve_db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir: {e}"))?;
    std::fs::create_dir_all(&data_dir).map_err(|e| format!("create data dir: {e}"))?;

    if let Some(path) = load_persisted_db_location(&data_dir) {
        return Ok(path);
    }
    Ok(data_dir.join(DEFAULT_DB_NAME))
}

pub fn save_db_location(app: &AppHandle, path: &Path) -> Result<(), String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("app data dir: {e}"))?;
    persist_db_location(&data_dir, path)
}

/// Close the live connection (via in-memory placeholder), run `op`, then reopen.
/// On success reopens `reopen_on_ok`; on failure reopens `reopen_on_err`.
pub fn with_db_closed<F, T>(
    state: &DbState,
    reopen_on_ok: &Path,
    reopen_on_err: &Path,
    op: F,
) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String>,
{
    {
        let mut guard = state.conn.lock().map_err(|e| e.to_string())?;
        let _ = guard.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        let old = std::mem::replace(
            &mut *guard,
            Connection::open_in_memory().map_err(|e| format!("temp db: {e}"))?,
        );
        drop(old);
    }

    let result = op();
    let reopen = if result.is_ok() {
        reopen_on_ok
    } else {
        reopen_on_err
    };
    let next = open_database_state(reopen);
    let status = next.snapshot_status()?;
    let conn = next
        .conn
        .into_inner()
        .map_err(|e| e.to_string())?;
    state.replace_open(conn, status)?;
    result
}

pub fn open_and_migrate(path: &Path) -> Result<Connection, String> {
    open_readwrite(path)
}

/// Retry read/write, then fall back to read-only, then unreadable.
pub fn open_database_state(path: &Path) -> DbState {
    match open_with_fallback(path) {
        Ok((conn, status)) => DbState::from_open(conn, status),
        Err(reason) => unreadable_state(path, reason),
    }
}

/// Re-open `path` into an existing `DbState` (Retry / Change Database).
pub fn reopen_into(state: &DbState, path: &Path) -> Result<DbStatus, String> {
    {
        let mut guard = state.conn.lock().map_err(|e| e.to_string())?;
        let _ = guard.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        let old = std::mem::replace(
            &mut *guard,
            Connection::open_in_memory().map_err(|e| format!("temp db: {e}"))?,
        );
        drop(old);
    }
    let next = open_database_state(path);
    let status = next.snapshot_status()?;
    let conn = next.conn.into_inner().map_err(|e| e.to_string())?;
    state.replace_open(conn, status.clone())?;
    Ok(status)
}

fn open_with_fallback(path: &Path) -> Result<(Connection, DbStatus), String> {
    let mut last_err = String::new();
    for attempt in 1..=STARTUP_ATTEMPTS {
        match open_readwrite(path) {
            Ok(conn) => {
                log::info!(
                    target: "promas::db",
                    "database ready read-write {} (attempt {attempt})",
                    path.display()
                );
                return Ok((conn, DbStatus::read_write(path)));
            }
            Err(e) => {
                last_err = e;
                log::warn!(
                    target: "promas::db",
                    "read-write open attempt {attempt}/{STARTUP_ATTEMPTS} failed {}: {last_err}",
                    path.display()
                );
                if attempt < STARTUP_ATTEMPTS && is_transient_db_error(&last_err) {
                    let backoff = STARTUP_BACKOFF_MS
                        .get((attempt - 1) as usize)
                        .copied()
                        .unwrap_or(1000);
                    std::thread::sleep(Duration::from_millis(backoff));
                    continue;
                }
                if !is_transient_db_error(&last_err) && !is_readonly_error(&last_err) {
                    break;
                }
            }
        }
    }

    if path.is_file() {
        match open_readonly(path) {
            Ok(conn) => {
                let reason = readonly_reason(&last_err);
                log::warn!(
                    target: "promas::db",
                    "opened view-only {}: {reason}",
                    path.display()
                );
                return Ok((conn, DbStatus::read_only(path, reason)));
            }
            Err(e) => {
                last_err = format!("{last_err}; read-only open failed: {e}");
            }
        }
    }

    Err(unreadable_reason(path, &last_err))
}

/// SQLite copies a read-only main database's mode onto `-shm`. After the
/// main file is writable again, Retry must restore sidecar writes or the
/// schema migrate still fails with "readonly database".
fn restore_writable_sidecars(path: &Path) {
    if !path.exists() {
        return;
    }
    let writable_main = std::fs::OpenOptions::new()
        .write(true)
        .open(path)
        .is_ok();
    if !writable_main {
        return;
    }
    for suffix in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{suffix}", path.display()));
        if !side.exists() {
            continue;
        }
        if std::fs::OpenOptions::new().write(true).open(&side).is_ok() {
            continue;
        }
        if let Ok(meta) = std::fs::metadata(&side) {
            let mut perms = meta.permissions();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                perms.set_mode(perms.mode() | 0o200);
            }
            #[cfg(not(unix))]
            {
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
            }
            if let Err(e) = std::fs::set_permissions(&side, perms) {
                log::warn!(
                    target: "promas::db",
                    "could not restore write permission on {}: {e}",
                    side.display()
                );
            }
        }
    }
}

fn open_readwrite(path: &Path) -> Result<Connection, String> {
    log::info!(target: "promas::db", "opening database {}", path.display());
    restore_writable_sidecars(path);
    let conn = Connection::open(path).map_err(|e| {
        log::error!(target: "promas::db", "open failed {}: {e}", path.display());
        format!("open db: {e}")
    })?;
    apply_busy_timeout(&conn)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")
        .map_err(|e| format!("pragma: {e}"))?;
    crate::search::register_search(&conn)?;
    create_schema(&conn).map_err(|e| {
        log::error!(target: "promas::db", "schema migrate failed {}: {e}", path.display());
        format!("schema: {e}")
    })?;
    log::info!(target: "promas::db", "database ready {}", path.display());
    Ok(conn)
}

fn open_readonly(path: &Path) -> Result<Connection, String> {
    match try_readonly_file(path) {
        Ok(conn) => Ok(conn),
        Err(first) => {
            log::warn!(
                target: "promas::db",
                "read-only open/probe failed {}: {first}; trying immutable URI",
                path.display()
            );
            try_readonly_immutable(path).map_err(|e| {
                format!("read-only open: {first}; immutable open: {e}")
            })
        }
    }
}

fn try_readonly_file(path: &Path) -> Result<Connection, String> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)
        .map_err(|e| format!("SQLITE_OPEN_READ_ONLY: {e}"))?;
    finish_readonly(conn)
}

fn try_readonly_immutable(path: &Path) -> Result<Connection, String> {
    let uri = sqlite_immutable_uri(path);
    let uri_flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(&uri, uri_flags)
        .map_err(|e| format!("immutable URI: {e}"))?;
    finish_readonly(conn)
}

fn finish_readonly(conn: Connection) -> Result<Connection, String> {
    apply_busy_timeout(&conn)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA query_only = ON;")
        .map_err(|e| format!("pragma: {e}"))?;
    crate::search::register_search(&conn)?;
    // Confirm the file is a readable PROMAS database.
    conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|e| format!("read-only probe: {e}"))?;
    Ok(conn)
}

fn apply_busy_timeout(conn: &Connection) -> Result<(), String> {
    conn.busy_timeout(BUSY_TIMEOUT)
        .map_err(|e| format!("busy_timeout: {e}"))
}

fn sqlite_immutable_uri(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let encoded = raw
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23")
        .replace(' ', "%20");
    if encoded.starts_with('/') {
        format!("file://{encoded}?mode=ro&immutable=1")
    } else {
        format!("file:///{encoded}?mode=ro&immutable=1")
    }
}

fn is_transient_db_error(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("busy")
        || e.contains("locked")
        || e.contains("readonly")
        || e.contains("read-only")
        || e.contains("unable to open")
        || e.contains("database is locked")
}

fn is_readonly_error(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("readonly") || e.contains("read-only") || e.contains("attempt to write a readonly")
}

fn readonly_reason(last_err: &str) -> String {
    if is_readonly_error(last_err) {
        "The database file is read-only (it may be syncing or locked).".into()
    } else if last_err.to_lowercase().contains("busy") || last_err.to_lowercase().contains("locked") {
        "The database is busy or locked (it may be syncing).".into()
    } else {
        format!("Promas could not write to the database ({last_err}).")
    }
}

fn unreadable_reason(path: &Path, last_err: &str) -> String {
    if path.as_os_str().is_empty() {
        return format!("Promas could not find the database path. {last_err}");
    }
    if !path.exists() {
        return format!(
            "The database file is missing or cannot be created: {}.",
            path.display()
        );
    }
    format!(
        "Promas could not read the database at {}. The file may be damaged or blocked by permissions.",
        path.display()
    )
}

fn unreadable_state(path: &Path, reason: String) -> DbState {
    let conn = Connection::open_in_memory().unwrap_or_else(|_| {
        Connection::open_in_memory().expect("in-memory sqlite")
    });
    let _ = apply_busy_timeout(&conn);
    DbState::from_open(conn, DbStatus::unreadable(path, reason))
}

fn create_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS sysdata (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            company TEXT NOT NULL DEFAULT '',
            address1 TEXT NOT NULL DEFAULT '',
            address2 TEXT NOT NULL DEFAULT '',
            city TEXT NOT NULL DEFAULT '',
            zip TEXT NOT NULL DEFAULT '',
            close_date TEXT,
            next_invoice INTEGER NOT NULL DEFAULT 1,
            next_order INTEGER NOT NULL DEFAULT 1,
            next_estimate INTEGER NOT NULL DEFAULT 1,
            terms_days INTEGER NOT NULL DEFAULT 7,
            interest_rate REAL NOT NULL DEFAULT 1.5
        );

        INSERT OR IGNORE INTO sysdata (id, company) VALUES (1, 'Q Maintenance Co.');

        CREATE TABLE IF NOT EXISTS companies (
            company_no TEXT PRIMARY KEY,
            name TEXT NOT NULL DEFAULT '',
            class TEXT NOT NULL DEFAULT '',
            street TEXT NOT NULL DEFAULT '',
            city TEXT NOT NULL DEFAULT '',
            state TEXT NOT NULL DEFAULT '',
            zip TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            phone2 TEXT NOT NULL DEFAULT '',
            phone3 TEXT NOT NULL DEFAULT '',
            phone4 TEXT NOT NULL DEFAULT '',
            contact TEXT NOT NULL DEFAULT '',
            enter_date TEXT,
            page_map TEXT NOT NULL DEFAULT '',
            last_pro_id INTEGER NOT NULL DEFAULT 0,
            memo TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS properties (
            company_no TEXT NOT NULL,
            pro_no TEXT NOT NULL,
            name TEXT NOT NULL DEFAULT '',
            class TEXT NOT NULL DEFAULT '',
            street TEXT NOT NULL DEFAULT '',
            city TEXT NOT NULL DEFAULT '',
            state TEXT NOT NULL DEFAULT '',
            zip TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            phone2 TEXT NOT NULL DEFAULT '',
            contact TEXT NOT NULL DEFAULT '',
            no_of_unit INTEGER NOT NULL DEFAULT 0,
            manager TEXT NOT NULL DEFAULT '',
            page_map TEXT NOT NULL DEFAULT '',
            key_info TEXT NOT NULL DEFAULT '',
            paint_time TEXT NOT NULL DEFAULT '',
            comment1 TEXT NOT NULL DEFAULT '',
            comment2 TEXT NOT NULL DEFAULT '',
            memo TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (company_no, pro_no),
            FOREIGN KEY (company_no) REFERENCES companies(company_no)
        );

        CREATE TABLE IF NOT EXISTS employees (
            emp_no TEXT PRIMARY KEY,
            name TEXT NOT NULL DEFAULT '',
            class TEXT NOT NULL DEFAULT '',
            street TEXT NOT NULL DEFAULT '',
            city TEXT NOT NULL DEFAULT '',
            state TEXT NOT NULL DEFAULT '',
            zip TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            contact TEXT NOT NULL DEFAULT '',
            enter_date TEXT,
            commission REAL NOT NULL DEFAULT 65.0,
            ssno TEXT NOT NULL DEFAULT '',
            birth_date TEXT,
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS work_types (
            code_no TEXT PRIMARY KEY,
            work_type TEXT NOT NULL DEFAULT 'P',
            description TEXT NOT NULL DEFAULT '',
            price REAL NOT NULL DEFAULT 0,
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS invoices (
            company_no TEXT NOT NULL,
            pro_no TEXT NOT NULL,
            sales_date TEXT NOT NULL,
            invoice INTEGER NOT NULL,
            order_no INTEGER NOT NULL DEFAULT 0,
            order_date TEXT,
            order_man TEXT NOT NULL DEFAULT '',
            sales_unit TEXT NOT NULL DEFAULT '',
            sales_size TEXT NOT NULL DEFAULT '',
            sales_total REAL NOT NULL DEFAULT 0,
            sales_pay REAL NOT NULL DEFAULT 0,
            sales_bal REAL NOT NULL DEFAULT 0,
            pay_total REAL NOT NULL DEFAULT 0,
            balance REAL NOT NULL DEFAULT 0,
            sales_term TEXT NOT NULL DEFAULT 'Net  7 Days',
            sales_due TEXT,
            cust_po_no TEXT NOT NULL DEFAULT '',
            discount_on INTEGER NOT NULL DEFAULT 0,
            discount REAL NOT NULL DEFAULT 0,
            deposit_ref TEXT NOT NULL DEFAULT '',
            material_cost REAL NOT NULL DEFAULT 0,
            paint_supply_co TEXT NOT NULL DEFAULT '',
            remark1 TEXT NOT NULL DEFAULT '',
            remark2 TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (company_no, pro_no, sales_date, invoice)
        );

        CREATE TABLE IF NOT EXISTS invoice_lines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_no TEXT NOT NULL,
            pro_no TEXT NOT NULL,
            sales_date TEXT NOT NULL,
            invoice INTEGER NOT NULL,
            line_no INTEGER NOT NULL,
            code_no TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            work_date TEXT,
            work_type TEXT NOT NULL DEFAULT '',
            price REAL NOT NULL DEFAULT 0,
            emp_no TEXT NOT NULL DEFAULT '',
            emp_price REAL NOT NULL DEFAULT 0,
            commission REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT '',
            UNIQUE (company_no, pro_no, sales_date, invoice, line_no)
        );

        CREATE TABLE IF NOT EXISTS cash_receipts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_no TEXT NOT NULL,
            sales_date TEXT NOT NULL,
            invoice INTEGER NOT NULL,
            payment REAL NOT NULL DEFAULT 0,
            pay_ref_no TEXT NOT NULL DEFAULT '',
            pay_date TEXT NOT NULL,
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS work_orders (
            company_no TEXT NOT NULL,
            pro_no TEXT NOT NULL,
            order_date TEXT NOT NULL,
            order_no INTEGER NOT NULL,
            work_date TEXT,
            order_unit TEXT NOT NULL DEFAULT '',
            order_size TEXT NOT NULL DEFAULT '',
            order_man TEXT NOT NULL DEFAULT '',
            order_by TEXT NOT NULL DEFAULT '',
            cust_po_no TEXT NOT NULL DEFAULT '',
            remark1 TEXT NOT NULL DEFAULT '',
            remark2 TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (company_no, pro_no, order_date, order_no)
        );

        CREATE TABLE IF NOT EXISTS work_order_lines (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_no TEXT NOT NULL,
            pro_no TEXT NOT NULL,
            order_date TEXT NOT NULL,
            order_no INTEGER NOT NULL,
            line_no INTEGER NOT NULL,
            code_no TEXT NOT NULL DEFAULT '',
            description TEXT NOT NULL DEFAULT '',
            work_type TEXT NOT NULL DEFAULT '',
            price REAL NOT NULL DEFAULT 0,
            UNIQUE (company_no, pro_no, order_date, order_no, line_no)
        );

        CREATE TABLE IF NOT EXISTS materials (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            emp_no TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            mat_date TEXT NOT NULL,
            amount REAL NOT NULL DEFAULT 0,
            status TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS estimates (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            company_no TEXT NOT NULL DEFAULT '',
            est_date TEXT,
            est_no INTEGER NOT NULL DEFAULT 0,
            form_no TEXT NOT NULL DEFAULT '',
            memo TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL DEFAULT '',
            voided INTEGER NOT NULL DEFAULT 0
        );

        CREATE TABLE IF NOT EXISTS forms (
            form_no TEXT PRIMARY KEY,
            content TEXT NOT NULL DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS work_persons (
            name TEXT PRIMARY KEY COLLATE NOCASE,
            worker_no TEXT NOT NULL DEFAULT '',
            address TEXT NOT NULL DEFAULT '',
            phone TEXT NOT NULL DEFAULT '',
            active INTEGER NOT NULL DEFAULT 1
        );

        CREATE TABLE IF NOT EXISTS paint_supply_cos (
            name TEXT PRIMARY KEY COLLATE NOCASE,
            sort_order INTEGER NOT NULL DEFAULT 1000
        );

        CREATE TABLE IF NOT EXISTS unit_sizes (
            name TEXT PRIMARY KEY COLLATE NOCASE,
            sort_order INTEGER NOT NULL DEFAULT 1000
        );

        CREATE TABLE IF NOT EXISTS job_descriptions (
            description TEXT PRIMARY KEY COLLATE NOCASE,
            sort_order INTEGER NOT NULL,
            price_single REAL,
            price_11 REAL,
            price_21 REAL,
            price_22 REAL,
            price_32 REAL,
            price_42 REAL,
            price_occupied REAL,
            fixed_price REAL
        );

        CREATE INDEX IF NOT EXISTS idx_companies_name ON companies(name);
        CREATE INDEX IF NOT EXISTS idx_properties_name ON properties(name);
        CREATE INDEX IF NOT EXISTS idx_invoices_invoice ON invoices(invoice);
        CREATE INDEX IF NOT EXISTS idx_invoices_date ON invoices(sales_date);
        CREATE INDEX IF NOT EXISTS idx_invoices_balance ON invoices(balance);
        CREATE INDEX IF NOT EXISTS idx_invoice_lines_invoice ON invoice_lines(invoice);
        CREATE INDEX IF NOT EXISTS idx_invoice_lines_emp ON invoice_lines(emp_no, work_date);
        CREATE INDEX IF NOT EXISTS idx_cash_invoice ON cash_receipts(invoice);
        CREATE INDEX IF NOT EXISTS idx_cash_date ON cash_receipts(pay_date);
        CREATE INDEX IF NOT EXISTS idx_materials_emp ON materials(emp_no, mat_date);
        "#,
    )?;
    // Existing dropdown names stay. New columns default to Active and a blank
    // worker number so a database that already has work_persons loses nobody.
    add_column_if_missing(
        conn,
        "work_persons",
        "worker_no",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    add_column_if_missing(conn, "work_persons", "active", "INTEGER NOT NULL DEFAULT 1")?;
    add_column_if_missing(
        conn,
        "work_persons",
        "address",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    add_column_if_missing(conn, "work_persons", "phone", "TEXT NOT NULL DEFAULT ''")?;
    ensure_app_meta(conn)?;
    let seeded = seed_work_persons(conn)?;
    // Fill numbers on the first migration, and when this open just copied
    // an empty catalog from employees. A number cleared after that stays blank.
    if seeded || !worker_no_backfill_done(conn)? {
        backfill_numeric_worker_numbers(conn)?;
        mark_worker_no_backfill_done(conn)?;
    }
    add_column_if_missing(conn, "invoices", "material_cost", "REAL NOT NULL DEFAULT 0")?;
    add_column_if_missing(
        conn,
        "invoices",
        "paint_supply_co",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    add_column_if_missing(
        conn,
        "paint_supply_cos",
        "sort_order",
        "INTEGER NOT NULL DEFAULT 1000",
    )?;
    seed_paint_supply_cos(conn)?;
    add_column_if_missing(conn, "job_descriptions", "price_occupied", "REAL")?;
    add_column_if_missing(conn, "job_descriptions", "size_prices", "TEXT")?;
    seed_job_descriptions(conn)?;
    seed_unit_sizes(conn)?;
    Ok(())
}

fn add_column_if_missing(conn: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let exists = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>>>()?
        .iter()
        .any(|name| name == column);
    if !exists {
        conn.execute(
            &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
            [],
        )?;
    }
    Ok(())
}

/// First launch only: copy employee names into the Work Person list.
/// Inserted rows are Active. A blank ID number is filled afterwards from a
/// numeric employees.emp_no. That is the same set of names the invoice
/// dropdown already offered.
pub(crate) fn seed_work_persons(conn: &Connection) -> Result<bool> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM work_persons", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(false);
    }
    conn.execute_batch(
        r#"INSERT OR IGNORE INTO work_persons (name)
           SELECT DISTINCT TRIM(name) FROM employees
           WHERE TRIM(COALESCE(name,'')) != ''"#,
    )?;
    let after: i64 = conn.query_row("SELECT COUNT(*) FROM work_persons", [], |r| r.get(0))?;
    Ok(after > 0)
}

/// Copy employees.emp_no into work_persons.worker_no when the ID is blank
/// and the employee number is all digits. The lowest number wins when one
/// name has several. A non-numeric emp_no (for example "E1") stays blank,
/// and a worker number the user already set is left alone.
pub(crate) fn backfill_numeric_worker_numbers(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"UPDATE work_persons
           SET worker_no = (
             SELECT TRIM(emp_no) FROM employees
             WHERE LOWER(TRIM(name)) = LOWER(TRIM(work_persons.name))
               AND TRIM(emp_no) GLOB '[0-9]*'
               AND TRIM(emp_no) NOT GLOB '*[^0-9]*'
             ORDER BY CAST(TRIM(emp_no) AS INTEGER), TRIM(emp_no)
             LIMIT 1
           )
           WHERE TRIM(COALESCE(worker_no, '')) = ''
             AND EXISTS (
               SELECT 1 FROM employees
               WHERE LOWER(TRIM(name)) = LOWER(TRIM(work_persons.name))
                 AND TRIM(emp_no) GLOB '[0-9]*'
                 AND TRIM(emp_no) NOT GLOB '*[^0-9]*'
             )"#,
    )?;
    Ok(())
}

const WORKER_NO_BACKFILL_KEY: &str = "worker_no_backfill_v1";

fn ensure_app_meta(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS app_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
         );",
    )?;
    Ok(())
}

fn worker_no_backfill_done(conn: &Connection) -> Result<bool> {
    ensure_app_meta(conn)?;
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM app_meta WHERE key = ?1",
        params![WORKER_NO_BACKFILL_KEY],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

pub(crate) fn mark_worker_no_backfill_done(conn: &Connection) -> Result<()> {
    ensure_app_meta(conn)?;
    conn.execute(
        "INSERT OR IGNORE INTO app_meta (key, value) VALUES (?1, '1')",
        params![WORKER_NO_BACKFILL_KEY],
    )?;
    Ok(())
}

/// First launch, and any later open of an empty catalog: copy the built-in
/// invoice descriptions and prices. A catalog that already has rows is left
/// alone, including after the user deletes one description.
pub(crate) fn seed_job_descriptions(conn: &Connection) -> Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM job_descriptions", [], |r| r.get(0))?;
    if count > 0 {
        return Ok(());
    }
    let sized: &[(&str, [f64; 6])] = &[
        (
            "Interior Painting of Wall/Closet Inside",
            [220.0, 245.0, 280.0, 295.0, 450.0, 545.0],
        ),
        (
            "Color Change of Walls and Closet to Navajo White",
            [176.0, 196.0, 224.0, 236.0, 360.0, 436.0],
        ),
        (
            "Painting of Ceiling",
            [75.0, 115.0, 125.0, 150.0, 175.0, 195.0],
        ),
        (
            "Color Change of Ceiling to Swiss Coffee",
            [60.0, 92.0, 100.0, 120.0, 140.0, 156.0],
        ),
        ("Paint Baseboard", [95.0, 105.0, 125.0, 125.0, 155.0, 250.0]),
        (
            "Plastic Covering of Floor",
            [95.0, 105.0, 125.0, 135.0, 165.0, 170.0],
        ),
        (
            "Paint All Enamel Surfaces with Hybrid Based Paint",
            [145.0, 180.0, 190.0, 195.0, 225.0, 255.0],
        ),
        (
            "2 Tone Colors: N/W + S/C",
            [70.0, 75.0, 80.0, 90.0, 95.0, 100.0],
        ),
        (
            "2 Tone Color: Hashed Hue + S/C",
            [70.0, 75.0, 80.0, 90.0, 95.0, 100.0],
        ),
    ];
    let fixed: &[(&str, f64)] = &[
        ("Paint Kitchen Cabinet Inside", 130.0),
        ("Paint Kitchen Cabinet Outside", 165.0),
        ("Paint Kitchen Cabinet Inside+Outside", 295.0),
        ("Varnish Kitchen Cabinet", 350.0),
        ("Paint Over Kitchen Cabinets Inside with Primer", 190.0),
        ("Paint Over Kitchen Cabinets Outside with Primer", 280.0),
    ];
    let mut order = 0i64;
    for (description, prices) in sized {
        order += 1;
        conn.execute(
            "INSERT INTO job_descriptions (
                description, sort_order,
                price_single, price_11, price_21, price_22, price_32, price_42, fixed_price
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL)",
            params![
                description,
                order,
                prices[0],
                prices[1],
                prices[2],
                prices[3],
                prices[4],
                prices[5],
            ],
        )?;
    }
    for (description, price) in fixed {
        order += 1;
        conn.execute(
            "INSERT INTO job_descriptions (
                description, sort_order,
                price_single, price_11, price_21, price_22, price_32, price_42, fixed_price
             ) VALUES (?1, ?2, NULL, NULL, NULL, NULL, NULL, NULL, ?3)",
            params![description, order, price],
        )?;
    }
    Ok(())
}

const PAINT_SUPPLY_SEED_KEY: &str = "paint_supply_seed_v1";
const UNIT_SIZES_SEED_KEY: &str = "unit_sizes_seed_v1";

const PAINT_SUPPLY_SEED: &[&str] = &[
    "Shilpark",
    "Dunn Edwards",
    "Sherman Williams",
    "Vista",
    "Home Depot",
    "Lowes",
];

const UNIT_SIZE_SEED: &[&str] = &[
    "Single",
    "1+1",
    "2+1",
    "2+2",
    "3+2",
    "1+1 Loft",
    "2+1 Loft",
    "2+2 Loft",
    "2+1.5",
    "2+2.5",
    "3+2.5",
];

fn meta_done(conn: &Connection, key: &str) -> Result<bool> {
    ensure_app_meta(conn)?;
    let n: i64 = conn.query_row(
        "SELECT COUNT(*) FROM app_meta WHERE key = ?1",
        params![key],
        |r| r.get(0),
    )?;
    Ok(n > 0)
}

fn mark_meta(conn: &Connection, key: &str) -> Result<()> {
    ensure_app_meta(conn)?;
    conn.execute(
        "INSERT OR IGNORE INTO app_meta (key, value) VALUES (?1, '1')",
        params![key],
    )?;
    Ok(())
}

/// Seed the paint-supply list once. Later deletes stay deleted. Names already
/// stored on invoices are copied on that first pass only.
fn seed_paint_supply_cos(conn: &Connection) -> Result<()> {
    if meta_done(conn, PAINT_SUPPLY_SEED_KEY)? {
        return Ok(());
    }
    for (index, name) in PAINT_SUPPLY_SEED.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO paint_supply_cos (name, sort_order) VALUES (?1, ?2)",
            params![name, (index as i64) + 1],
        )?;
    }
    conn.execute(
        r#"INSERT OR IGNORE INTO paint_supply_cos (name, sort_order)
           SELECT DISTINCT TRIM(paint_supply_co), 1000 FROM invoices
           WHERE TRIM(COALESCE(paint_supply_co,'')) != ''"#,
        [],
    )?;
    mark_meta(conn, PAINT_SUPPLY_SEED_KEY)
}

/// Seed unit sizes once. A list the user clears is not filled again.
fn seed_unit_sizes(conn: &Connection) -> Result<()> {
    if meta_done(conn, UNIT_SIZES_SEED_KEY)? {
        return Ok(());
    }
    for (index, name) in UNIT_SIZE_SEED.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO unit_sizes (name, sort_order) VALUES (?1, ?2)",
            params![name, (index as i64) + 1],
        )?;
    }
    mark_meta(conn, UNIT_SIZES_SEED_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_column_if_missing_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE invoices (invoice INTEGER);")
            .unwrap();
        add_column_if_missing(
            &conn,
            "invoices",
            "material_cost",
            "REAL NOT NULL DEFAULT 0",
        )
        .unwrap();
        add_column_if_missing(
            &conn,
            "invoices",
            "material_cost",
            "REAL NOT NULL DEFAULT 0",
        )
        .unwrap();
        add_column_if_missing(
            &conn,
            "invoices",
            "paint_supply_co",
            "TEXT NOT NULL DEFAULT ''",
        )
        .unwrap();
        let mut stmt = conn.prepare("PRAGMA table_info(invoices)").unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .filter_map(|r| r.ok())
            .collect();
        assert!(cols.iter().any(|c| c == "material_cost"));
        assert!(cols.iter().any(|c| c == "paint_supply_co"));
    }

    #[test]
    fn open_and_migrate_creates_schema_and_sysdata() {
        let dir = std::env::temp_dir().join(format!("promas_db_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("promas.db");
        let conn = open_and_migrate(&path).expect("migrate");
        let company: String = conn
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert!(!company.is_empty());
        let tables: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='companies'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(tables, 1);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn vacuum_into_exports_copy() {
        let dir = std::env::temp_dir().join(format!("promas_vac_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("promas.db");
        let export = dir.join("export.db");
        let conn = open_and_migrate(&path).expect("migrate");
        conn.execute("UPDATE sysdata SET company=?1 WHERE id=1", ["Export Co"])
            .unwrap();
        conn.execute("VACUUM INTO ?1", [export.display().to_string()])
            .unwrap();
        assert!(export.exists());
        let exported = Connection::open(&export).unwrap();
        let company: String = exported
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(company, "Export Co");
        drop(conn);
        drop(exported);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn with_db_closed_reopens_on_success() {
        let dir = std::env::temp_dir().join(format!("promas_closed_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("promas.db");
        let conn = open_and_migrate(&path).unwrap();
        let state = DbState::from_open(conn, DbStatus::read_write(&path));
        with_db_closed(&state, &path, &path, || {
            assert!(path.exists());
            Ok::<_, String>(())
        })
        .unwrap();
        let guard = state.conn.lock().unwrap();
        let _: String = guard
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        drop(guard);
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_db_file_path_rejects_empty_and_folders() {
        assert!(normalize_db_file_path("").is_err());
        assert!(normalize_db_file_path("   ").is_err());
        assert!(normalize_db_file_path(".").is_err());
        let dir = std::env::temp_dir().join(format!("promas_norm_dir_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert!(normalize_db_file_path(dir.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_db_file_path_adds_db_extension() {
        let p = normalize_db_file_path(r"C:\data\mydata").unwrap();
        assert_eq!(p.extension().and_then(|e| e.to_str()), Some("db"));
        let p2 = normalize_db_file_path(r"C:\data\keep.sqlite").unwrap();
        assert_eq!(p2.extension().and_then(|e| e.to_str()), Some("sqlite"));
    }

    #[test]
    fn persist_and_load_db_location() {
        let dir = std::env::temp_dir().join(format!("promas_loc_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = dir.join("custom").join("acct.db");
        persist_db_location(&dir, &db).unwrap();
        let loaded = load_persisted_db_location(&dir).unwrap();
        assert_eq!(loaded, db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn switching_to_existing_db_preserves_data() {
        let dir = std::env::temp_dir().join(format!("promas_keep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let current = dir.join("current.db");
        let existing = dir.join("existing.db");

        let keep = open_and_migrate(&existing).unwrap();
        keep.execute("UPDATE sysdata SET company=?1 WHERE id=1", ["Keep Me"])
            .unwrap();
        drop(keep);

        let conn = open_and_migrate(&current).unwrap();
        let state = DbState::from_open(conn, DbStatus::read_write(&current));
        // Switch to existing — must not wipe "Keep Me"
        with_db_closed(&state, &existing, &current, || Ok::<_, String>(())).unwrap();

        let company: String = state
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(company, "Keep Me");
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_or_create_via_with_db_closed_creates_new_file() {
        let dir = std::env::temp_dir().join(format!("promas_switch_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let current = dir.join("old.db");
        let new_path = dir.join("nested").join("new.db");
        let conn = open_and_migrate(&current).unwrap();
        let state = DbState::from_open(conn, DbStatus::read_write(&current));
        assert!(!new_path.exists());
        ensure_db_parent(&new_path).unwrap();
        with_db_closed(&state, &new_path, &current, || Ok::<_, String>(())).unwrap();
        assert!(new_path.exists());
        let company: String = state
            .conn
            .lock()
            .unwrap()
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert!(!company.is_empty());
        drop(state);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_replace_database_copies_and_keeps_bak() {
        let dir = std::env::temp_dir().join(format!("promas_imp_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let current = dir.join("live.db");
        let source = dir.join("incoming.db");
        let c1 = open_and_migrate(&current).unwrap();
        c1.execute("UPDATE sysdata SET company=?1 WHERE id=1", ["Old Co"])
            .unwrap();
        drop(c1);
        let c2 = open_and_migrate(&source).unwrap();
        c2.execute("UPDATE sysdata SET company=?1 WHERE id=1", ["New Co"])
            .unwrap();
        drop(c2);

        import_replace_database(&current, &source).unwrap();
        assert!(current.with_extension("db.bak").exists());
        let opened = Connection::open(&current).unwrap();
        let company: String = opened
            .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(company, "New Co");
        assert!(import_replace_database(&current, &current).is_err());
        drop(opened);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
