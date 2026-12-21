//! View-only fallback, retry, write guard, and unreadable recovery.

use promas_lib::db::{
    open_and_migrate, open_database_state, reopen_into, require_readable, require_writable,
    DbState, DbStatus, MODE_READ_ONLY, MODE_READ_WRITE, MODE_UNREADABLE, VIEW_ONLY_WRITE_ERROR,
};
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

fn temp_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "promas_ro_{label}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn seed_db(path: &Path) {
    let conn = open_and_migrate(path).expect("seed migrate");
    conn.execute(
        "INSERT INTO companies (company_no, name, class, state) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["1000", "ACME Prop", "A", "CA"],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO properties (company_no, pro_no, name) VALUES (?1, ?2, ?3)",
        rusqlite::params!["1000", "01", "Bldg A"],
    )
    .unwrap();
    drop(conn);
}

fn chmod(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(mode);
        fs::set_permissions(path, perms).unwrap();
    }
    #[cfg(not(unix))]
    {
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_readonly(mode & 0o222 == 0);
        fs::set_permissions(path, perms).unwrap();
    }
}

fn restore_writable(dir: &Path, path: &Path) {
    chmod(dir, 0o755);
    if path.exists() {
        chmod(path, 0o644);
    }
    for suffix in ["-wal", "-shm"] {
        let extra = PathBuf::from(format!("{}{suffix}", path.display()));
        if extra.exists() {
            chmod(&extra, 0o644);
        }
    }
}

fn leave_uncheckpointed_wal(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    conn.execute(
        "INSERT INTO companies (company_no, name, class, state) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["2000", "WAL Co", "B", "CA"],
    )
    .unwrap();
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    let wal_bytes = fs::read(&wal).unwrap_or_default();
    let shm_bytes = fs::read(&shm).ok();
    drop(conn);
    if !wal_bytes.is_empty() {
        fs::write(&wal, wal_bytes).unwrap();
    }
    if let Some(bytes) = shm_bytes {
        fs::write(&shm, bytes).unwrap();
    }
}

#[test]
fn current_rw_open_still_migrates() {
    let dir = temp_dir("rw");
    let path = dir.join("promas.db");
    let conn = open_and_migrate(&path).expect("rw migrate");
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
    drop(conn);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn readonly_db_file_opens_view_only_instead_of_failing() {
    let dir = temp_dir("file");
    let path = dir.join("promas.db");
    seed_db(&path);
    chmod(&path, 0o444);

    // Document the old crash path: a plain migrate still cannot write.
    let migrate_err = open_and_migrate(&path).expect_err("migrate must still refuse a readonly file");
    assert!(
        migrate_err.to_lowercase().contains("readonly"),
        "{migrate_err}"
    );

    let state = open_database_state(&path);
    let status = state.snapshot_status().unwrap();
    assert_eq!(status.mode, MODE_READ_ONLY, "{status:?}");
    assert_eq!(status.db_path, path.display().to_string());
    assert!(!status.reason.is_empty());

    require_readable(&state).expect("reads allowed");
    let write_err = require_writable(&state).expect_err("writes blocked");
    assert_eq!(write_err, VIEW_ONLY_WRITE_ERROR);

    let name: String = state
        .conn
        .lock()
        .unwrap()
        .query_row(
            "SELECT name FROM companies WHERE company_no='1000'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(name, "ACME Prop");

    let insert = state.conn.lock().unwrap().execute(
        "INSERT INTO companies (company_no, name) VALUES ('3000', 'Nope')",
        [],
    );
    assert!(insert.is_err(), "sqlite itself must reject writes");

    restore_writable(&dir, &path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn readonly_directory_with_wal_opens_view_only() {
    let dir = temp_dir("wal");
    let path = dir.join("promas.db");
    seed_db(&path);
    leave_uncheckpointed_wal(&path);

    chmod(&path, 0o444);
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    if wal.exists() {
        chmod(&wal, 0o444);
    }
    if shm.exists() {
        chmod(&shm, 0o444);
    }
    chmod(&dir, 0o555);

    let migrate_err = open_and_migrate(&path).expect_err("migrate fails on readonly wal folder");
    assert!(
        migrate_err.to_lowercase().contains("readonly")
            || migrate_err.to_lowercase().contains("open db")
            || migrate_err.to_lowercase().contains("schema"),
        "{migrate_err}"
    );

    let state = open_database_state(&path);
    let status = state.snapshot_status().unwrap();
    assert_eq!(status.mode, MODE_READ_ONLY, "{status:?}");

    let count: i64 = state
        .conn
        .lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .unwrap();
    assert!(count >= 1, "view-only open must still read companies");

    restore_writable(&dir, &path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn readonly_wal_without_shm_opens_view_only_via_immutable() {
    use rusqlite::OpenFlags;

    let dir = temp_dir("wal_noshm");
    let path = dir.join("promas.db");
    seed_db(&path);
    leave_uncheckpointed_wal(&path);

    let wal = PathBuf::from(format!("{}-wal", path.display()));
    let shm = PathBuf::from(format!("{}-shm", path.display()));
    assert!(
        wal.exists() && fs::metadata(&wal).unwrap().len() > 0,
        "expected an uncheckpointed -wal"
    );
    if shm.exists() {
        fs::remove_file(&shm).unwrap();
    }
    assert!(!shm.exists(), "fixture must omit -shm");

    chmod(&path, 0o444);
    chmod(&wal, 0o444);
    chmod(&dir, 0o555);

    // Normal read-only open can succeed, then the first read fails when SQLite
    // cannot create -shm in a read-only folder.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if let Ok(conn) = Connection::open_with_flags(&path, flags) {
        if let Err(e) =
            conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        {
            eprintln!("REPRO wal without shm: readonly probe failed: {e}");
        }
        drop(conn);
    }

    let state = open_database_state(&path);
    let status = state.snapshot_status().unwrap();
    assert_eq!(
        status.mode, MODE_READ_ONLY,
        "WAL without -shm must open View-Only, not Recovery: {status:?}"
    );
    let count: i64 = state
        .conn
        .lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM companies", [], |r| r.get(0))
        .unwrap();
    assert!(count >= 1, "immutable fallback must still read companies");

    restore_writable(&dir, &path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn switching_from_readonly_to_writable_updates_mode() {
    let dir = temp_dir("switch");
    let readonly_path = dir.join("locked.db");
    let writable_path = dir.join("live.db");
    seed_db(&readonly_path);
    seed_db(&writable_path);
    chmod(&readonly_path, 0o444);

    let state = open_database_state(&readonly_path);
    assert_eq!(state.snapshot_status().unwrap().mode, MODE_READ_ONLY);

    let status = reopen_into(&state, &writable_path).unwrap();
    assert_eq!(status.mode, MODE_READ_WRITE, "{status:?}");
    require_writable(&state).unwrap();
    state
        .conn
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO companies (company_no, name, class, state) VALUES ('5000', 'Switched', 'A', 'CA')",
            [],
        )
        .expect("writes work after switching to a writable database");

    restore_writable(&dir, &readonly_path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn transient_readonly_lock_retries_until_writable() {
    let dir = temp_dir("retry");
    let path = dir.join("promas.db");
    seed_db(&path);
    chmod(&path, 0o444);

    let path_clone = path.clone();
    let unlock = thread::spawn(move || {
        thread::sleep(Duration::from_millis(500));
        chmod(&path_clone, 0o644);
    });

    let state = open_database_state(&path);
    unlock.join().unwrap();
    let status = state.snapshot_status().unwrap();
    assert_eq!(status.mode, MODE_READ_WRITE, "{status:?}");

    state
        .conn
        .lock()
        .unwrap()
        .execute(
            "INSERT INTO companies (company_no, name, class, state) VALUES ('4000', 'Retry Co', 'A', 'CA')",
            [],
        )
        .expect("writes work after retry");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn retry_from_view_only_to_read_write_runs_migrations() {
    let dir = temp_dir("promote");
    let path = dir.join("promas.db");
    seed_db(&path);
    chmod(&path, 0o444);

    let state = open_database_state(&path);
    assert_eq!(state.snapshot_status().unwrap().mode, MODE_READ_ONLY);

    chmod(&path, 0o644);
    let status = reopen_into(&state, &path).unwrap();
    assert_eq!(status.mode, MODE_READ_WRITE, "{status:?}");
    require_writable(&state).unwrap();

    // Migrations leave sysdata in place.
    let company: String = state
        .conn
        .lock()
        .unwrap()
        .query_row("SELECT company FROM sysdata WHERE id=1", [], |r| r.get(0))
        .unwrap();
    assert!(!company.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_database_is_unreadable_not_a_startup_crash() {
    let dir = temp_dir("missing");
    // A parent that is a file cannot hold a new database on Windows or Unix.
    // Directory chmod 555 is ignored on Windows, so it is not a reliable fixture.
    let blocker = dir.join("not-a-folder");
    fs::write(&blocker, b"not a directory").unwrap();
    let path = blocker.join("gone.db");

    let state = open_database_state(&path);
    let status = state.snapshot_status().unwrap();
    assert_eq!(status.mode, MODE_UNREADABLE, "{status:?}");
    assert!(status.reason.to_lowercase().contains("missing") || !status.reason.is_empty());
    assert!(require_readable(&state).is_err());
    assert!(require_writable(&state).is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_database_is_unreadable() {
    let dir = temp_dir("corrupt");
    let path = dir.join("promas.db");
    fs::write(&path, b"this is not a sqlite database").unwrap();

    let state = open_database_state(&path);
    let status = state.snapshot_status().unwrap();
    assert_eq!(status.mode, MODE_UNREADABLE, "{status:?}");
    assert_eq!(status.db_path, path.display().to_string());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn write_guard_allows_reads_in_view_only() {
    let dir = temp_dir("guard");
    let path = dir.join("promas.db");
    seed_db(&path);
    chmod(&path, 0o444);
    let state = open_database_state(&path);
    require_readable(&state).unwrap();
    let err = require_writable(&state).unwrap_err();
    assert!(err.contains("View-Only"));
    assert!(err.contains("Retry"));

    let props: i64 = state
        .conn
        .lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM properties", [], |r| r.get(0))
        .unwrap();
    assert_eq!(props, 1);

    restore_writable(&dir, &path);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn db_status_serializes_camel_case() {
    let status = DbStatus::read_only(Path::new("C:\\data\\promas.db"), "syncing");
    let json = serde_json::to_value(&status).unwrap();
    assert_eq!(json["mode"], "read-only");
    assert_eq!(json["dbPath"], "C:\\data\\promas.db");
    assert_eq!(json["reason"], "syncing");
}

#[test]
fn db_state_from_open_keeps_status() {
    let state = DbState::from_open(
        Connection::open_in_memory().unwrap(),
        DbStatus::read_write(Path::new("x.db")),
    );
    assert_eq!(state.snapshot_status().unwrap().mode, MODE_READ_WRITE);
}
