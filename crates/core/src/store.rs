//! SQLite store and content-addressed blobs for phonedriver (decision D1444).

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use rusqlite;
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::home::{self, Home};

pub const SCHEMA_VERSION: i64 = 1;
pub const TRACE_RETENTION: Duration = Duration::from_secs(7 * 24 * 3600);
pub const RECORDING_RETENTION: Duration = Duration::from_secs(24 * 3600);
pub const TMP_RETENTION: Duration = Duration::from_secs(24 * 3600);
pub const PICTURE_BUDGET_BYTES: u64 = 256 << 20;

static BLOB_LOCK: Mutex<()> = Mutex::new(());

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS blobs (
    sha256 TEXT PRIMARY KEY,
    size INTEGER NOT NULL,
    kind TEXT NOT NULL,
    created_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS blobs_kind_created ON blobs(kind, created_ms);
CREATE TABLE IF NOT EXISTS devices (
    id TEXT PRIMARY KEY,
    model TEXT NOT NULL DEFAULT '',
    os TEXT NOT NULL DEFAULT '',
    platform TEXT NOT NULL DEFAULT '',
    first_seen_ms INTEGER NOT NULL,
    last_seen_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    device TEXT,
    opened_at_ms INTEGER NOT NULL,
    closed_at_ms INTEGER
);
CREATE TABLE IF NOT EXISTS events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    t_ms INTEGER NOT NULL,
    session TEXT,
    device TEXT,
    method TEXT NOT NULL,
    params TEXT NOT NULL,
    ok INTEGER NOT NULL,
    summary TEXT NOT NULL,
    ms INTEGER NOT NULL,
    settle_ms INTEGER,
    changed INTEGER,
    new_screen INTEGER,
    extra TEXT,
    screen_sha256 TEXT REFERENCES blobs(sha256),
    FOREIGN KEY(session) REFERENCES sessions(id),
    FOREIGN KEY(device) REFERENCES devices(id)
);
CREATE INDEX IF NOT EXISTS events_device_t ON events(device, t_ms);
CREATE INDEX IF NOT EXISTS events_t ON events(t_ms);
CREATE INDEX IF NOT EXISTS events_session ON events(session);
CREATE TABLE IF NOT EXISTS actions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    t_ms INTEGER NOT NULL,
    session TEXT,
    picture_session TEXT NOT NULL,
    device TEXT NOT NULL,
    method TEXT NOT NULL,
    action TEXT NOT NULL,
    n INTEGER NOT NULL,
    status TEXT NOT NULL,
    ok INTEGER NOT NULL,
    changed INTEGER,
    settled INTEGER,
    timeout INTEGER NOT NULL DEFAULT 0,
    nochange TEXT,
    before_sha256 TEXT REFERENCES blobs(sha256),
    after_sha256 TEXT REFERENCES blobs(sha256),
    before_name TEXT,
    after_name TEXT,
    before_bytes INTEGER,
    after_bytes INTEGER,
    before_seq INTEGER,
    before_pts_us INTEGER,
    after_seq INTEGER,
    after_pts_us INTEGER,
    step INTEGER,
    missing_before TEXT,
    missing_after TEXT,
    withheld TEXT,
    FOREIGN KEY(session) REFERENCES sessions(id),
    FOREIGN KEY(device) REFERENCES devices(id)
);
CREATE INDEX IF NOT EXISTS actions_picture ON actions(picture_session, n);
CREATE INDEX IF NOT EXISTS actions_t ON actions(t_ms);
CREATE INDEX IF NOT EXISTS actions_device_t ON actions(device, t_ms);
CREATE TABLE IF NOT EXISTS recordings (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    path TEXT NOT NULL UNIQUE,
    steps_path TEXT,
    device TEXT,
    session TEXT,
    created_ms INTEGER NOT NULL,
    bytes INTEGER,
    ms INTEGER,
    frames INTEGER,
    width INTEGER,
    height INTEGER
);
CREATE INDEX IF NOT EXISTS recordings_created ON recordings(created_ms);
CREATE TABLE IF NOT EXISTS checkpoints (
    device TEXT NOT NULL,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    app TEXT,
    app_name TEXT,
    at_ms INTEGER NOT NULL,
    bytes INTEGER NOT NULL,
    PRIMARY KEY(device, name)
);
CREATE TABLE IF NOT EXISTS checkpoint_files (
    device TEXT NOT NULL,
    name TEXT NOT NULL,
    path TEXT NOT NULL,
    kind TEXT NOT NULL,
    mode INTEGER NOT NULL,
    data BLOB,
    PRIMARY KEY(device, name, path),
    FOREIGN KEY(device, name) REFERENCES checkpoints(device, name) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS settings_before (
    device TEXT NOT NULL,
    key TEXT NOT NULL,
    was TEXT NOT NULL,
    set_value TEXT NOT NULL,
    PRIMARY KEY(device, key)
);
CREATE TABLE IF NOT EXISTS demo_before (
    device TEXT PRIMARY KEY,
    on_at_ms INTEGER NOT NULL,
    record TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS env_before (
    device TEXT PRIMARY KEY,
    record TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS tokens (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    token TEXT NOT NULL,
    updated_ms INTEGER NOT NULL,
    PRIMARY KEY(kind, id)
);
CREATE TABLE IF NOT EXISTS forks (
    position INTEGER NOT NULL,
    id TEXT PRIMARY KEY,
    of TEXT NOT NULL,
    name TEXT NOT NULL,
    number INTEGER NOT NULL,
    boot_id TEXT
);
CREATE TABLE IF NOT EXISTS default_device (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    device TEXT NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS wifi_remembered (
    udid TEXT PRIMARY KEY,
    added_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS wifi_offers (
    device TEXT PRIMARY KEY,
    yes INTEGER NOT NULL,
    at_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS wifi_pairings (
    udid TEXT PRIMARY KEY,
    record BLOB NOT NULL,
    updated_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS xctest_marks (
    udid TEXT PRIMARY KEY,
    at_ms INTEGER NOT NULL
);
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkRecord {
    pub id: String,
    pub of: String,
    pub name: String,
    pub number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boot_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointMeta {
    pub name: String,
    pub kind: String,
    pub app: Option<String>,
    pub app_name: Option<String>,
    pub at_ms: u64,
    pub bytes: u64,
}

pub struct EventInput<'a> {
    pub t_ms: i64,
    pub session: &'a str,
    pub device: Option<&'a str>,
    pub method: &'a str,
    pub params: &'a Value,
    pub ok: bool,
    pub summary: &'a str,
    pub ms: i64,
    pub settle_ms: Option<i64>,
    pub changed: Option<bool>,
    pub new_screen: Option<bool>,
    pub extra: Option<&'a Value>,
    pub screen_sha256: Option<&'a str>,
}

pub struct ActionInput<'a> {
    pub t_ms: i64,
    pub session: &'a str,
    pub picture_session: &'a str,
    pub device: &'a str,
    pub method: &'a str,
    pub action: &'a str,
    pub n: i64,
    pub status: &'a str,
    pub ok: bool,
    pub changed: Option<bool>,
    pub settled: Option<bool>,
    pub timeout: bool,
    pub nochange: Option<&'a Value>,
    pub step: Option<i64>,
    pub missing_before: Option<&'a str>,
    pub missing_after: Option<&'a str>,
    pub withheld: Option<&'a str>,
    pub before_name: Option<&'a str>,
    pub after_name: Option<&'a str>,
    pub before_sha256: Option<&'a str>,
    pub after_sha256: Option<&'a str>,
    pub before_seq: Option<i64>,
    pub before_pts_us: Option<i64>,
    pub after_seq: Option<i64>,
    pub after_pts_us: Option<i64>,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct PruneReport {
    pub events_deleted: u64,
    pub actions_deleted: u64,
    pub blobs_deleted: u64,
    pub orphan_blobs_deleted: u64,
    pub orphan_files_deleted: u64,
    pub recordings_deleted: u64,
    pub files_deleted: u64,
    pub bytes_freed: u64,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct InvariantReport {
    pub schema_version: i64,
    pub integrity_ok: bool,
    pub integrity_messages: Vec<String>,
    pub foreign_key_violations: i64,
    pub missing_blob_refs: i64,
    pub missing_blob_files: i64,
    pub orphan_blobs: i64,
    pub orphan_files: i64,
    pub dangling_rows: i64,
}

impl InvariantReport {
    pub fn ok(&self) -> bool {
        self.schema_version == SCHEMA_VERSION
            && self.integrity_ok
            && self.foreign_key_violations == 0
            && self.missing_blob_refs == 0
            && self.missing_blob_files == 0
            && self.orphan_blobs == 0
            && self.orphan_files == 0
            && self.dangling_rows == 0
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn db_error(home: &(impl Home + ?Sized), e: impl std::fmt::Display) -> String {
    format!("{}: {e}", home::store_db(home).display())
}

pub fn open(home: &(impl Home + ?Sized)) -> Result<Connection, String> {
    let root = home.root();
    home::create_dir_private(&root).map_err(|e| {
        format!(
            "cannot create {}: {e}. Check the directory's permissions or set another root with PHONEDRIVER_HOME; run `phonedriver paths`.",
            root.display()
        )
    })?;
    let path = home::store_db(home);
    let needs_init = !path.exists()
        || std::fs::metadata(&path)
            .map(|m| m.len() == 0)
            .unwrap_or(false);
    if needs_init {
        let tmp = home::tmp_dir(home);
        home::create_dir_private(&tmp).map_err(|e| db_error(home, e))?;
        let lock_path = tmp.join(".store-init.lock");
        let lock = home::options_private()
            .create(true)
            .write(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| db_error(home, e))?;
        lock.lock().map_err(|e| db_error(home, e))?;
        let result = open_and_init(home, &path);
        drop(lock);
        let _ = std::fs::remove_file(&lock_path);
        return result;
    }
    open_and_init(home, &path)
}

fn open_and_init(home: &(impl Home + ?Sized), path: &Path) -> Result<Connection, String> {
    let existed = path.exists();
    let was_empty = existed
        && std::fs::metadata(path)
            .map(|m| m.len() == 0)
            .unwrap_or(false);
    if existed && !path.is_file() {
        return Err(format!(
            "{} is not a file; move it aside or set another root with PHONEDRIVER_HOME",
            path.display()
        ));
    }
    if !existed || was_empty {
        match home::options_private()
            .write(true)
            .create_new(true)
            .open(path)
        {
            Ok(file) => {
                drop(file);
                home::secure_file(path, 0o600).map_err(|e| db_error(home, e))?;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(db_error(home, e)),
        }
    }
    let mut conn = Connection::open(path).map_err(|e| db_error(home, e))?;
    conn.busy_timeout(Duration::from_secs(10))
        .map_err(|e| db_error(home, e))?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = NORMAL;")
        .map_err(|e| db_error(home, e))?;
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .map_err(|e| db_error(home, e))?;
    if version == 0 {
        let tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| db_error(home, e))?;
        if tables > 0 {
            return Err(format!(
                "{} has schema version 0 but already holds tables; move it aside or set another root with PHONEDRIVER_HOME. Run `phonedriver paths` to see the layout.",
                path.display()
            ));
        }
        let tx = conn.transaction().map_err(|e| db_error(home, e))?;
        tx.execute_batch(SCHEMA).map_err(|e| db_error(home, e))?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)
            .map_err(|e| db_error(home, e))?;
        tx.commit().map_err(|e| db_error(home, e))?;
        conn.execute_batch("PRAGMA journal_mode = WAL;")
            .map_err(|e| db_error(home, e))?;
    } else if version > SCHEMA_VERSION {
        return Err(format!(
            "{} uses schema version {} (phonedriver supports {}). Upgrade phonedriver or set another root with PHONEDRIVER_HOME; run `phonedriver paths` to see the layout.",
            path.display(),
            version,
            SCHEMA_VERSION
        ));
    } else if version != SCHEMA_VERSION {
        return Err(format!(
            "{} uses unsupported schema version {} (this phonedriver supports {}); set another root with PHONEDRIVER_HOME.",
            path.display(),
            version,
            SCHEMA_VERSION
        ));
    } else {
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .map_err(|e| db_error(home, e))?;
        if !mode.eq_ignore_ascii_case("wal") {
            conn.execute_batch("PRAGMA journal_mode = WAL;")
                .map_err(|e| db_error(home, e))?;
        }
    }
    home::secure_db_files(home);
    Ok(conn)
}

pub fn ensure_db(home: &(impl Home + ?Sized)) -> Result<(), String> {
    let _ = open(home)?;
    let lock = home::tmp_dir(home).join(".store-init.lock");
    if home::store_db(home).is_file() {
        let _ = std::fs::remove_file(lock);
    }
    Ok(())
}

pub fn existing_schema(home: &(impl Home + ?Sized)) -> Result<Option<i64>, String> {
    let path = home::store_db(home);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    if bytes.is_empty() {
        return Ok(Some(0));
    }
    if bytes.len() < 100 {
        return Err(format!("{} is not a valid SQLite database", path.display()));
    }
    let version = u32::from_be_bytes([bytes[60], bytes[61], bytes[62], bytes[63]]) as i64;
    Ok(Some(version))
}

fn write<T>(
    home: &(impl Home + ?Sized),
    f: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T>,
) -> Result<T, String> {
    let mut conn = open(home)?;
    // Immediate: SQLite retries a busy write lock until busy_timeout, but fails a
    // deferred read-then-write upgrade in WAL at once when a writer has committed since.
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|e| db_error(home, e))?;
    let out = f(&tx).map_err(|e| db_error(home, e))?;
    tx.commit().map_err(|e| db_error(home, e))?;
    home::secure_db_files(home);
    Ok(out)
}

fn platform_of(device: &str) -> &str {
    device.split_once(':').map_or("unknown", |(p, _)| p)
}

fn touch_device(
    tx: &Transaction<'_>,
    device: &str,
    model: Option<&str>,
    os: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO devices(id, model, os, platform, first_seen_ms, last_seen_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?5)
         ON CONFLICT(id) DO UPDATE SET
             model = CASE WHEN devices.model = '' THEN excluded.model ELSE devices.model END,
             os = CASE WHEN devices.os = '' THEN excluded.os ELSE devices.os END,
             last_seen_ms = excluded.last_seen_ms",
        params![
            device,
            model.unwrap_or(""),
            os.unwrap_or(""),
            platform_of(device),
            now
        ],
    )?;
    Ok(())
}

fn touch_session(
    tx: &Transaction<'_>,
    session: &str,
    device: Option<&str>,
    now: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO sessions(id, device, opened_at_ms, closed_at_ms)
         VALUES (?1, ?2, ?3, NULL)
         ON CONFLICT(id) DO UPDATE SET
             device = COALESCE(sessions.device, excluded.device),
             closed_at_ms = NULL",
        params![session, device, now],
    )?;
    Ok(())
}

pub fn close_session(home: &(impl Home + ?Sized), session: &str) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "UPDATE sessions SET closed_at_ms = ?2 WHERE id = ?1 AND closed_at_ms IS NULL",
            params![session, now],
        )?;
        Ok(())
    })
}

pub fn insert_event(home: &(impl Home + ?Sized), event: &EventInput<'_>) -> Result<i64, String> {
    if let Some(sha) = event.screen_sha256 {
        validate_sha(sha)?;
    }
    write(home, |tx| {
        if let Some(device) = event.device {
            touch_device(tx, device, None, None, event.t_ms)?;
        }
        touch_session(tx, event.session, event.device, event.t_ms)?;
        let params = serde_json::to_string(event.params)
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        let extra = event
            .extra
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
        tx.execute(
            "INSERT INTO events(t_ms, session, device, method, params, ok, summary, ms, settle_ms, changed, new_screen, extra, screen_sha256)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                event.t_ms,
                event.session,
                event.device,
                event.method,
                params,
                event.ok as i64,
                event.summary,
                event.ms,
                event.settle_ms,
                event.changed.map(i64::from),
                event.new_screen.map(i64::from),
                extra,
                event.screen_sha256,
            ],
        )?;
        Ok(tx.last_insert_rowid())
    })
}

pub fn insert_action(home: &(impl Home + ?Sized), action: &ActionInput<'_>) -> Result<i64, String> {
    for sha in [action.before_sha256, action.after_sha256]
        .into_iter()
        .flatten()
    {
        validate_sha(sha)?;
    }
    let nochange = action
        .nochange
        .map(serde_json::to_string)
        .transpose()
        .map_err(|e| e.to_string())?;
    let now = now_ms();
    write(home, |tx| {
        touch_device(tx, action.device, None, None, now)?;
        touch_session(tx, action.session, Some(action.device), now)?;
        tx.execute(
            "INSERT INTO actions(t_ms, session, picture_session, device, method, action, n, status, ok, changed, settled, timeout, nochange, before_sha256, after_sha256, before_name, after_name, before_bytes, after_bytes, before_seq, before_pts_us, after_seq, after_pts_us, step, missing_before, missing_after, withheld)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, NULL, NULL, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
            params![
                action.t_ms,
                action.session,
                action.picture_session,
                action.device,
                action.method,
                action.action,
                action.n,
                action.status,
                action.ok as i64,
                action.changed.map(i64::from),
                action.settled.map(i64::from),
                action.timeout as i64,
                nochange,
                action.before_sha256,
                action.after_sha256,
                action.before_name,
                action.after_name,
                action.before_seq,
                action.before_pts_us,
                action.after_seq,
                action.after_pts_us,
                action.step,
                action.missing_before,
                action.missing_after,
                action.withheld,
            ],
        )?;
        Ok(tx.last_insert_rowid())
    })
}

#[allow(clippy::too_many_arguments)]
pub fn update_action_side(
    home: &(impl Home + ?Sized),
    picture_session: &str,
    n: i64,
    side: &str,
    sha256: &str,
    name: &str,
    bytes: i64,
    seq: Option<i64>,
    pts_us: Option<i64>,
) -> Result<(), String> {
    validate_sha(sha256)?;
    write(home, |tx| {
        match side {
            "before" => {
                tx.execute(
                    "UPDATE actions SET before_sha256 = ?1, before_name = ?2, before_bytes = ?3, before_seq = ?4, before_pts_us = ?5 WHERE picture_session = ?6 AND n = ?7",
                    params![sha256, name, bytes, seq, pts_us, picture_session, n],
                )?;
            }
            "after" => {
                tx.execute(
                    "UPDATE actions SET after_sha256 = ?1, after_name = ?2, after_bytes = ?3, after_seq = ?4, after_pts_us = ?5 WHERE picture_session = ?6 AND n = ?7",
                    params![sha256, name, bytes, seq, pts_us, picture_session, n],
                )?;
            }
            other => {
                return Err(rusqlite::Error::InvalidParameterName(other.to_string()));
            }
        }
        Ok(())
    })
}

pub struct EvidenceEvent {
    pub session: Option<String>,
    pub device: Option<String>,
    pub extra: Option<Value>,
}

pub fn event_by_id(home: &(impl Home + ?Sized), id: i64) -> Option<EvidenceEvent> {
    let conn = open(home).ok()?;
    conn.query_row(
        "SELECT session, device, extra FROM events WHERE id = ?1",
        params![id],
        |r| {
            Ok(EvidenceEvent {
                session: r.get(0)?,
                device: r.get(1)?,
                extra: r
                    .get::<_, Option<String>>(2)?
                    .and_then(|s| serde_json::from_str(&s).ok()),
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub struct ActionRow {
    pub session: Option<String>,
    pub device: String,
    pub status: String,
    pub ok: bool,
    pub changed: Option<bool>,
    pub settled: Option<bool>,
    pub withheld: Option<String>,
    pub missing_before: Option<String>,
    pub missing_after: Option<String>,
    pub before_sha256: Option<String>,
    pub after_sha256: Option<String>,
    pub before_name: Option<String>,
    pub after_name: Option<String>,
}

pub fn action_by_picture(
    home: &(impl Home + ?Sized),
    picture_session: &str,
    n: i64,
    session: &str,
    device: &str,
) -> Option<ActionRow> {
    let conn = open(home).ok()?;
    conn.query_row(
        "SELECT session, device, status, ok, changed, settled, withheld, missing_before, missing_after, before_sha256, after_sha256, before_name, after_name FROM actions WHERE picture_session = ?1 AND n = ?2 AND session = ?3 AND device = ?4 ORDER BY id DESC LIMIT 1",
        params![picture_session, n, session, device],
        |r| {
            Ok(ActionRow {
                session: r.get(0)?,
                device: r.get(1)?,
                status: r.get(2)?,
                ok: r.get::<_, i64>(3)? != 0,
                changed: r.get::<_, Option<i64>>(4)?.map(|v| v != 0),
                settled: r.get::<_, Option<i64>>(5)?.map(|v| v != 0),
                withheld: r.get(6)?,
                missing_before: r.get(7)?,
                missing_after: r.get(8)?,
                before_sha256: r.get(9)?,
                after_sha256: r.get(10)?,
                before_name: r.get(11)?,
                after_name: r.get(12)?,
            })
        },
    )
    .optional()
    .ok()
    .flatten()
}

pub fn finish_evidence(
    home: &(impl Home + ?Sized),
    picture_session: &str,
    n: i64,
    state: &str,
) -> Result<(), String> {
    write(home, |tx| {
        let rows = {
            let mut stmt = tx.prepare(
                r#"SELECT id, extra FROM events WHERE method = 'act' AND extra LIKE '%"evidence"%'"#,
            )?;
            stmt.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?
        };
        for (id, raw) in rows {
            let Some(mut extra) = raw.and_then(|s| serde_json::from_str::<Value>(&s).ok()) else {
                continue;
            };
            let Some(ev) = extra.get_mut("evidence").and_then(Value::as_object_mut) else {
                continue;
            };
            if ev.get("picture_session").and_then(Value::as_str) != Some(picture_session)
                || ev.get("n").and_then(Value::as_i64) != Some(n)
            {
                continue;
            }
            ev.insert("state".into(), Value::String(state.to_string()));
            tx.execute(
                "UPDATE events SET extra = ?1 WHERE id = ?2",
                params![extra.to_string(), id],
            )?;
        }
        Ok(())
    })
}

pub fn clear_action_side(
    home: &(impl Home + ?Sized),
    picture_session: &str,
    n: i64,
    side: &str,
) -> Result<(), String> {
    write(home, |tx| {
        let updated = match side {
            "before" => tx.execute(
                "UPDATE actions SET before_sha256 = NULL, before_name = NULL, before_bytes = NULL WHERE picture_session = ?1 AND n = ?2",
                params![picture_session, n],
            )?,
            "after" => tx.execute(
                "UPDATE actions SET after_sha256 = NULL, after_name = NULL, after_bytes = NULL WHERE picture_session = ?1 AND n = ?2",
                params![picture_session, n],
            )?,
            other => return Err(rusqlite::Error::InvalidParameterName(other.to_string())),
        };
        let _ = updated;
        Ok(())
    })
}

pub fn action_sha(
    home: &(impl Home + ?Sized),
    picture_session: &str,
    n: i64,
    side: &str,
) -> Option<String> {
    let conn = open(home).ok()?;
    let column = match side {
        "before" => "before_sha256",
        "after" => "after_sha256",
        _ => return None,
    };
    conn.query_row(
        &format!("SELECT {column} FROM actions WHERE picture_session = ?1 AND n = ?2 ORDER BY id DESC LIMIT 1"),
        params![picture_session, n],
        |r| r.get::<_, Option<String>>(0),
    )
    .optional()
    .ok()
    .flatten()
    .flatten()
}

fn validate_sha(sha: &str) -> Result<(), String> {
    if sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("invalid blob hash \"{sha}\""))
    }
}

pub fn put_blob(home: &(impl Home + ?Sized), kind: &str, bytes: &[u8]) -> Result<String, String> {
    let _lock = BLOB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let path = home::blob_path(home, &sha);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    home::create_dir_private(parent)
        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    if !path.is_file() {
        let tmp = parent.join(format!(".{sha}.{}.tmp", std::process::id()));
        let _ = std::fs::remove_file(&tmp);
        let mut file = home::options_private()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        let write = (|| -> std::io::Result<()> {
            home::secure_file(&tmp, 0o600)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            drop(file);
            std::fs::rename(&tmp, &path)?;
            home::sync_dir(parent);
            Ok(())
        })();
        if let Err(e) = write {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("cannot write {}: {e}", path.display()));
        }
        let _ = home::secure_file(&path, 0o600);
    }
    let created = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT INTO blobs(sha256, size, kind, created_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(sha256) DO UPDATE SET size = excluded.size",
            params![sha, bytes.len() as i64, kind, created],
        )?;
        Ok(())
    })?;
    Ok(sha)
}

pub fn get_blob(home: &(impl Home + ?Sized), sha256: &str) -> Result<Vec<u8>, String> {
    validate_sha(sha256)?;
    let path = home::blob_path(home, sha256);
    std::fs::read(&path).map_err(|e| format!("cannot read blob {} ({e})", path.display()))
}

pub fn sweep_older_than(dir: &Path, age: Duration) -> (u64, u64) {
    fn sweep(dir: &Path, age: Duration, removed: &mut u64, bytes: &mut u64) -> bool {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return false;
        };
        let older = |entry: &std::fs::DirEntry| {
            entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .is_some_and(|e| e > age)
        };
        let mut emptied = false;
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                let inner = sweep(&path, age, removed, bytes);
                if (inner || older(&entry)) && std::fs::remove_dir(&path).is_ok() {
                    emptied = true;
                }
                emptied |= inner;
            } else if older(&entry) {
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(&path).is_ok() {
                    *removed += 1;
                    *bytes += size;
                    emptied = true;
                }
            }
        }
        emptied
    }
    let mut removed = 0;
    let mut bytes = 0;
    sweep(dir, age, &mut removed, &mut bytes);
    (removed, bytes)
}

fn blob_files(root: &Path) -> Vec<(PathBuf, String, u64)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, String, u64)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                walk(&path, out);
            } else if kind.is_file() {
                let name = entry.file_name().to_string_lossy().into_owned();
                let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
                out.push((path, name, size));
            }
        }
    }
    let mut out = Vec::new();
    walk(&home::blobs_dir(&root.to_path_buf()), &mut out);
    out
}

fn remove_empty_blob_dirs(home: &(impl Home + ?Sized)) {
    fn walk(dir: &Path) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|k| k.is_dir()) {
                walk(&path);
                let _ = std::fs::remove_dir(&path);
            }
        }
    }
    walk(&home::blobs_dir(home));
}

fn referenced_blobs(tx: &Transaction<'_>) -> rusqlite::Result<HashSet<String>> {
    let mut set = HashSet::new();
    let mut stmt = tx.prepare(
        "SELECT before_sha256 FROM actions WHERE before_sha256 IS NOT NULL
         UNION SELECT after_sha256 FROM actions WHERE after_sha256 IS NOT NULL
         UNION SELECT screen_sha256 FROM events WHERE screen_sha256 IS NOT NULL",
    )?;
    let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
    for row in rows {
        set.insert(row?);
    }
    Ok(set)
}

pub fn prune_pictures(home: &(impl Home + ?Sized)) -> Result<u64, String> {
    let _lock = BLOB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut removed: Vec<(String, u64)> = Vec::new();
    {
        let mut conn = open(home)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| db_error(home, e))?;
        let total: i64 = tx
            .query_row(
                "SELECT COALESCE(SUM(size), 0) FROM blobs WHERE kind = 'picture'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| db_error(home, e))?;
        if total > PICTURE_BUDGET_BYTES as i64 {
            let mut budget = total;
            let candidates: Vec<(String, i64)> = {
                let mut stmt = tx
                    .prepare(
                        "SELECT b.sha256, b.size FROM blobs b
                         WHERE b.kind = 'picture'
                           AND NOT EXISTS (SELECT 1 FROM events e WHERE e.screen_sha256 = b.sha256)
                         ORDER BY b.created_ms ASC, b.sha256 ASC",
                    )
                    .map_err(|e| db_error(home, e))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(|e| db_error(home, e))?;
                rows.filter_map(Result::ok).collect()
            };
            for (sha, size) in candidates {
                if budget <= PICTURE_BUDGET_BYTES as i64 {
                    break;
                }
                tx.execute(
                    "UPDATE actions SET before_sha256 = NULL WHERE before_sha256 = ?1",
                    params![sha],
                )
                .map_err(|e| db_error(home, e))?;
                tx.execute(
                    "UPDATE actions SET after_sha256 = NULL WHERE after_sha256 = ?1",
                    params![sha],
                )
                .map_err(|e| db_error(home, e))?;
                if tx
                    .execute("DELETE FROM blobs WHERE sha256 = ?1", params![sha])
                    .map_err(|e| db_error(home, e))?
                    > 0
                {
                    budget -= size;
                    removed.push((sha, size.max(0) as u64));
                }
            }
        }
        tx.commit().map_err(|e| db_error(home, e))?;
        home::secure_db_files(home);
    }
    let mut freed = 0u64;
    for (sha, _) in removed {
        let path = home::blob_path(home, &sha);
        if let Ok(meta) = std::fs::symlink_metadata(&path)
            && meta.is_file()
            && std::fs::remove_file(&path).is_ok()
        {
            freed += meta.len();
        }
    }
    Ok(freed)
}

pub fn prune(home: &(impl Home + ?Sized)) -> Result<PruneReport, String> {
    let _lock = BLOB_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let now = now_ms();
    let trace_cutoff = now - TRACE_RETENTION.as_millis() as i64;
    let recording_cutoff = now - RECORDING_RETENTION.as_millis() as i64;
    let mut report = PruneReport::default();
    let mut removed_hashes: Vec<(String, u64)> = Vec::new();
    let mut frozen_recordings: Vec<(String, Option<String>)> = Vec::new();

    {
        let mut conn = open(home)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| db_error(home, e))?;
        report.actions_deleted = tx
            .execute("DELETE FROM actions WHERE t_ms < ?1", params![trace_cutoff])
            .map_err(|e| db_error(home, e))? as u64;
        report.events_deleted = tx
            .execute("DELETE FROM events WHERE t_ms < ?1", params![trace_cutoff])
            .map_err(|e| db_error(home, e))? as u64;
        {
            let mut stmt = tx
                .prepare("SELECT path, steps_path FROM recordings WHERE created_ms < ?1")
                .map_err(|e| db_error(home, e))?;
            let rows = stmt
                .query_map(params![recording_cutoff], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
                })
                .map_err(|e| db_error(home, e))?;
            for row in rows {
                frozen_recordings.push(row.map_err(|e| db_error(home, e))?);
            }
            report.recordings_deleted = tx
                .execute(
                    "DELETE FROM recordings WHERE created_ms < ?1",
                    params![recording_cutoff],
                )
                .map_err(|e| db_error(home, e))? as u64;
        }
        let total: i64 = tx
            .query_row(
                "SELECT COALESCE(SUM(size), 0) FROM blobs WHERE kind = 'picture'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| db_error(home, e))?;
        if total > PICTURE_BUDGET_BYTES as i64 {
            let mut budget = total;
            let candidates: Vec<(String, i64)> = {
                let mut stmt = tx
                    .prepare(
                        "SELECT b.sha256, b.size FROM blobs b
                         WHERE b.kind = 'picture'
                           AND NOT EXISTS (SELECT 1 FROM events e WHERE e.screen_sha256 = b.sha256)
                         ORDER BY b.created_ms ASC, b.sha256 ASC",
                    )
                    .map_err(|e| db_error(home, e))?;
                let rows = stmt
                    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(|e| db_error(home, e))?;
                rows.filter_map(Result::ok).collect()
            };
            for (sha, size) in candidates {
                if budget <= PICTURE_BUDGET_BYTES as i64 {
                    break;
                }
                tx.execute(
                    "UPDATE actions SET before_sha256 = NULL WHERE before_sha256 = ?1",
                    params![sha],
                )
                .map_err(|e| db_error(home, e))?;
                tx.execute(
                    "UPDATE actions SET after_sha256 = NULL WHERE after_sha256 = ?1",
                    params![sha],
                )
                .map_err(|e| db_error(home, e))?;
                let deleted = tx
                    .execute("DELETE FROM blobs WHERE sha256 = ?1", params![sha])
                    .map_err(|e| db_error(home, e))?;
                if deleted > 0 {
                    budget -= size;
                    removed_hashes.push((sha, size.max(0) as u64));
                    report.blobs_deleted += 1;
                }
            }
        }
        let orphans: Vec<(String, i64)> = {
            let mut stmt = tx
                .prepare(
                    "SELECT b.sha256, b.size FROM blobs b
                     WHERE NOT EXISTS (SELECT 1 FROM actions a WHERE a.before_sha256 = b.sha256 OR a.after_sha256 = b.sha256)
                       AND NOT EXISTS (SELECT 1 FROM events e WHERE e.screen_sha256 = b.sha256)",
                )
                .map_err(|e| db_error(home, e))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| db_error(home, e))?;
            rows.filter_map(Result::ok).collect()
        };
        for (sha, size) in orphans {
            let deleted = tx
                .execute("DELETE FROM blobs WHERE sha256 = ?1", params![sha])
                .map_err(|e| db_error(home, e))?;
            if deleted > 0 {
                removed_hashes.push((sha, size.max(0) as u64));
                report.orphan_blobs_deleted += 1;
                report.blobs_deleted += 1;
            }
        }
        let _ = referenced_blobs(&tx).map_err(|e| db_error(home, e))?;
        tx.commit().map_err(|e| db_error(home, e))?;
        home::secure_db_files(home);
    }

    for (sha, size) in &removed_hashes {
        let path = home::blob_path(home, sha);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => {
                let actual = meta.len();
                if std::fs::remove_file(&path).is_ok() {
                    report.files_deleted += 1;
                    report.bytes_freed += actual;
                }
            }
            _ => {
                let _ = size;
            }
        }
    }
    let root = home.root();
    let recordings_dir = home::recordings_dir(home);
    for (path, steps) in &frozen_recordings {
        for candidate in [Some(path.clone()), steps.clone()].into_iter().flatten() {
            let p = PathBuf::from(&candidate);
            let abs = std::path::absolute(&p).unwrap_or_else(|_| p.clone());
            let base =
                std::path::absolute(&recordings_dir).unwrap_or_else(|_| recordings_dir.clone());
            if abs.starts_with(&base)
                && let Ok(meta) = std::fs::symlink_metadata(&abs)
                && meta.is_file()
                && std::fs::remove_file(&abs).is_ok()
            {
                report.files_deleted += 1;
                report.bytes_freed += meta.len();
            }
        }
    }
    let (_, rec_bytes) = sweep_older_than(&recordings_dir, RECORDING_RETENTION);
    report.bytes_freed += rec_bytes;
    let (tmp_files, tmp_bytes) = sweep_older_than(&home::tmp_dir(home), TMP_RETENTION);
    report.files_deleted += tmp_files;
    report.bytes_freed += tmp_bytes;
    let (camera_files, camera_bytes) = sweep_older_than(&home::camera_dir(home), TMP_RETENTION);
    report.files_deleted += camera_files;
    report.bytes_freed += camera_bytes;

    let remaining: HashSet<String> = {
        let conn = open(home)?;
        let mut stmt = conn
            .prepare("SELECT sha256 FROM blobs")
            .map_err(|e| db_error(home, e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| db_error(home, e))?;
        rows.filter_map(Result::ok).collect()
    };
    for (path, name, size) in blob_files(&root) {
        if !remaining.contains(&name) && std::fs::remove_file(&path).is_ok() {
            report.files_deleted += 1;
            report.orphan_files_deleted += 1;
            report.bytes_freed += size;
        }
    }
    remove_empty_blob_dirs(home);
    Ok(report)
}

pub fn check_invariants(home: &(impl Home + ?Sized)) -> Result<InvariantReport, String> {
    let conn = open(home)?;
    let mut report = InvariantReport {
        schema_version: conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(|e| db_error(home, e))?,
        ..Default::default()
    };
    {
        let mut stmt = conn
            .prepare("PRAGMA integrity_check")
            .map_err(|e| db_error(home, e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| db_error(home, e))?;
        for row in rows {
            let msg = row.map_err(|e| db_error(home, e))?;
            if msg != "ok" {
                report.integrity_messages.push(msg);
            }
        }
        report.integrity_ok = report.integrity_messages.is_empty();
    }
    {
        let mut stmt = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| db_error(home, e))?;
        let rows = stmt
            .query_map([], |_| Ok(()))
            .map_err(|e| db_error(home, e))?;
        report.foreign_key_violations = rows.filter_map(Result::ok).count() as i64;
    }
    report.missing_blob_refs = conn
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM actions a WHERE (a.before_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = a.before_sha256)) OR (a.after_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = a.after_sha256))) +
                (SELECT COUNT(*) FROM events e WHERE e.screen_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = e.screen_sha256))",
            [],
            |r| r.get(0),
        )
        .map_err(|e| db_error(home, e))?;
    report.dangling_rows = conn
        .query_row(
            "SELECT
                (SELECT COUNT(*) FROM actions a WHERE (a.before_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = a.before_sha256)) OR (a.after_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = a.after_sha256))) +
                (SELECT COUNT(*) FROM events e WHERE e.screen_sha256 IS NOT NULL AND NOT EXISTS (SELECT 1 FROM blobs b WHERE b.sha256 = e.screen_sha256))",
            [],
            |r| r.get(0),
        )
        .map_err(|e| db_error(home, e))?;
    let referenced: Vec<String> = {
        let mut stmt = conn
            .prepare(
                "SELECT before_sha256 FROM actions WHERE before_sha256 IS NOT NULL
                 UNION SELECT after_sha256 FROM actions WHERE after_sha256 IS NOT NULL
                 UNION SELECT screen_sha256 FROM events WHERE screen_sha256 IS NOT NULL",
            )
            .map_err(|e| db_error(home, e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| db_error(home, e))?;
        rows.filter_map(Result::ok).collect()
    };
    report.missing_blob_files = referenced
        .iter()
        .filter(|sha| !home::blob_path(home, sha).is_file())
        .count() as i64;
    let known: HashSet<String> = {
        let mut stmt = conn
            .prepare("SELECT sha256 FROM blobs")
            .map_err(|e| db_error(home, e))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(|e| db_error(home, e))?;
        rows.filter_map(Result::ok).collect()
    };
    let referenced_set: HashSet<String> = referenced.into_iter().collect();
    report.orphan_blobs = known
        .iter()
        .filter(|sha| !referenced_set.contains(*sha))
        .count() as i64;
    report.orphan_files = blob_files(&home.root())
        .into_iter()
        .filter(|(_, name, _)| !known.contains(name))
        .count() as i64;
    Ok(report)
}

pub fn add_recording(
    home: &(impl Home + ?Sized),
    path: &Path,
    steps_path: Option<&Path>,
    device: &str,
    session: &str,
) -> Result<(), String> {
    let now = now_ms();
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let steps = steps_path.map(|p| {
        std::path::absolute(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .display()
            .to_string()
    });
    write(home, |tx| {
        touch_device(tx, device, None, None, now)?;
        touch_session(tx, session, Some(device), now)?;
        tx.execute(
            "INSERT INTO recordings(path, steps_path, device, session, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(path) DO UPDATE SET steps_path = excluded.steps_path, device = excluded.device, session = excluded.session, created_ms = excluded.created_ms",
            params![path.display().to_string(), steps, device, session, now],
        )?;
        Ok(())
    })
}

pub fn finish_recording(
    home: &(impl Home + ?Sized),
    path: &Path,
    bytes: Option<u64>,
    ms: Option<u64>,
    frames: Option<u64>,
    width: Option<u64>,
    height: Option<u64>,
) -> Result<(), String> {
    let path = std::path::absolute(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .display()
        .to_string();
    write(home, |tx| {
        tx.execute(
            "UPDATE recordings SET bytes = COALESCE(?2, bytes), ms = COALESCE(?3, ms), frames = COALESCE(?4, frames), width = COALESCE(?5, width), height = COALESCE(?6, height) WHERE path = ?1",
            params![path, bytes.map(|v| v as i64), ms.map(|v| v as i64), frames.map(|v| v as i64), width.map(|v| v as i64), height.map(|v| v as i64)],
        )?;
        Ok(())
    })
}

pub fn checkpoint_get(
    home: &(impl Home + ?Sized),
    device: &str,
    name: &str,
) -> Result<Option<CheckpointMeta>, String> {
    let conn = open(home)?;
    let meta = conn
        .query_row(
            "SELECT name, kind, app, app_name, at_ms, bytes FROM checkpoints WHERE device = ?1 AND name = ?2",
            params![device, name],
            |r| {
                Ok(CheckpointMeta {
                    name: r.get(0)?,
                    kind: r.get(1)?,
                    app: r.get(2)?,
                    app_name: r.get(3)?,
                    at_ms: r.get::<_, i64>(4)? as u64,
                    bytes: r.get::<_, i64>(5)? as u64,
                })
            },
        )
        .optional()
        .map_err(|e| db_error(home, e))?;
    Ok(meta)
}

pub fn checkpoint_list(
    home: &(impl Home + ?Sized),
    device: &str,
) -> Result<Vec<CheckpointMeta>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT name, kind, app, app_name, at_ms, bytes FROM checkpoints WHERE device = ?1 ORDER BY at_ms DESC, name ASC")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map(params![device], |r| {
            Ok(CheckpointMeta {
                name: r.get(0)?,
                kind: r.get(1)?,
                app: r.get(2)?,
                app_name: r.get(3)?,
                at_ms: r.get::<_, i64>(4)? as u64,
                bytes: r.get::<_, i64>(5)? as u64,
            })
        })
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}

pub fn checkpoint_save(
    home: &(impl Home + ?Sized),
    device: &str,
    meta: &CheckpointMeta,
    data_dir: Option<&Path>,
) -> Result<(), String> {
    let now = now_ms();
    let mut files: Vec<(String, String, i64, Option<Vec<u8>>)> = Vec::new();
    if let Some(dir) = data_dir {
        fn walk(
            root: &Path,
            dir: &Path,
            out: &mut Vec<(String, String, i64, Option<Vec<u8>>)>,
        ) -> std::io::Result<()> {
            let mut entries: Vec<_> =
                std::fs::read_dir(dir)?.collect::<std::io::Result<Vec<_>>>()?;
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                let path = entry.path();
                let rel = path
                    .strip_prefix(root)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                let meta = std::fs::symlink_metadata(&path)?;
                #[cfg(unix)]
                let mode = {
                    use std::os::unix::fs::PermissionsExt;
                    (meta.permissions().mode() & 0o777) as i64
                };
                #[cfg(not(unix))]
                let mode = 0;
                if meta.file_type().is_symlink() {
                    let target = std::fs::read_link(&path)?;
                    out.push((
                        rel,
                        "symlink".into(),
                        mode,
                        Some(target.to_string_lossy().as_bytes().to_vec()),
                    ));
                } else if meta.is_dir() {
                    out.push((rel, "dir".into(), mode, None));
                    walk(root, &path, out)?;
                } else if meta.is_file() {
                    out.push((rel, "file".into(), mode, Some(std::fs::read(&path)?)));
                }
            }
            Ok(())
        }
        walk(dir, dir, &mut files).map_err(|e| {
            format!(
                "cannot read checkpoint staging folder {}: {e}",
                dir.display()
            )
        })?;
    }
    write(home, |tx| {
        touch_device(tx, device, None, None, now)?;
        tx.execute(
            "DELETE FROM checkpoint_files WHERE device = ?1 AND name = ?2",
            params![device, meta.name],
        )?;
        tx.execute(
            "DELETE FROM checkpoints WHERE device = ?1 AND name = ?2",
            params![device, meta.name],
        )?;
        tx.execute(
            "INSERT INTO checkpoints(device, name, kind, app, app_name, at_ms, bytes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                device,
                meta.name,
                meta.kind,
                meta.app,
                meta.app_name,
                meta.at_ms as i64,
                meta.bytes as i64
            ],
        )?;
        for (path, kind, mode, data) in &files {
            tx.execute(
                "INSERT INTO checkpoint_files(device, name, path, kind, mode, data) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![device, meta.name, path, kind, mode, data],
            )?;
        }
        Ok(())
    })
}

pub fn checkpoint_remove(
    home: &(impl Home + ?Sized),
    device: &str,
    name: &str,
) -> Result<bool, String> {
    write(home, |tx| {
        tx.execute(
            "DELETE FROM checkpoint_files WHERE device = ?1 AND name = ?2",
            params![device, name],
        )?;
        let removed = tx.execute(
            "DELETE FROM checkpoints WHERE device = ?1 AND name = ?2",
            params![device, name],
        )?;
        Ok(removed > 0)
    })
}

fn safe_relative(path: &str) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for part in path.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') {
            return Err(format!("checkpoint file path \"{path}\" is not safe"));
        }
        out.push(part);
    }
    Ok(out)
}

pub fn checkpoint_materialize(
    home: &(impl Home + ?Sized),
    device: &str,
    name: &str,
    dest: &Path,
) -> Result<u64, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT path, kind, mode, data FROM checkpoint_files WHERE device = ?1 AND name = ?2 ORDER BY path")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map(params![device, name], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<Vec<u8>>>(3)?,
            ))
        })
        .map_err(|e| db_error(home, e))?;
    if let Some(parent) = dest.parent() {
        home::create_dir_private(parent)
            .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    std::fs::create_dir_all(dest).map_err(|e| format!("cannot create {}: {e}", dest.display()))?;
    let mut count = 0;
    for row in rows {
        let (rel, kind, _mode, data) = row.map_err(|e| db_error(home, e))?;
        let path = dest.join(safe_relative(&rel)?);
        match kind.as_str() {
            "dir" => {
                std::fs::create_dir_all(&path)
                    .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
                #[cfg(unix)]
                home::secure_file(&path, (_mode as u32) & 0o777).ok();
            }
            "file" => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
                }
                std::fs::write(&path, data.unwrap_or_default())
                    .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
                #[cfg(unix)]
                home::secure_file(&path, (_mode as u32) & 0o777).ok();
            }
            "symlink" => {
                if let Some(parent) = path.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
                }
                let target =
                    String::from_utf8(data.unwrap_or_default()).map_err(|e| e.to_string())?;
                #[cfg(unix)]
                std::os::unix::fs::symlink(target, &path)
                    .map_err(|e| format!("cannot create {}: {e}", path.display()))?;
                #[cfg(not(unix))]
                let _ = target;
            }
            other => return Err(format!("unknown checkpoint file kind {other}")),
        }
        count += 1;
    }
    Ok(count)
}

pub fn settings_get(
    home: &(impl Home + ?Sized),
    device: &str,
) -> Result<Vec<(String, String, String)>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT key, was, set_value FROM settings_before WHERE device = ?1 ORDER BY key")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map(params![device], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}

pub fn settings_replace(
    home: &(impl Home + ?Sized),
    device: &str,
    items: &[(String, String, String)],
) -> Result<(), String> {
    write(home, |tx| {
        tx.execute(
            "DELETE FROM settings_before WHERE device = ?1",
            params![device],
        )?;
        for (key, was, set) in items {
            tx.execute(
                "INSERT INTO settings_before(device, key, was, set_value) VALUES (?1, ?2, ?3, ?4)",
                params![device, key, was, set],
            )?;
        }
        Ok(())
    })
}

pub fn demo_get(home: &(impl Home + ?Sized), device: &str) -> Result<Option<String>, String> {
    let conn = open(home)?;
    let found: Option<(i64, String)> = conn
        .query_row(
            "SELECT on_at_ms, record FROM demo_before WHERE device = ?1",
            params![device],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| db_error(home, e))?;
    Ok(found.map(|(at, record)| {
        let mut value: Value = serde_json::from_str(&record).unwrap_or(Value::Null);
        if let Some(object) = value.as_object_mut() {
            object.insert("on_at_ms".into(), Value::from(at));
        }
        value.to_string()
    }))
}

pub fn demo_set(
    home: &(impl Home + ?Sized),
    device: &str,
    on_at_ms: Option<i64>,
    record: Option<&str>,
) -> Result<(), String> {
    write(home, |tx| {
        match (on_at_ms, record) {
            (Some(at), Some(record)) => {
                tx.execute(
                    "INSERT INTO demo_before(device, on_at_ms, record) VALUES (?1, ?2, ?3)
                     ON CONFLICT(device) DO UPDATE SET on_at_ms = excluded.on_at_ms, record = excluded.record",
                    params![device, at, record],
                )?;
            }
            _ => {
                tx.execute("DELETE FROM demo_before WHERE device = ?1", params![device])?;
            }
        }
        Ok(())
    })
}

pub fn demo_all(home: &(impl Home + ?Sized)) -> Result<Vec<(String, String)>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT device, on_at_ms, record FROM demo_before ORDER BY device")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map([], |r| {
            let device: String = r.get(0)?;
            let at: i64 = r.get(1)?;
            let record: String = r.get(2)?;
            let mut value: Value = serde_json::from_str(&record).unwrap_or(Value::Null);
            if let Some(object) = value.as_object_mut() {
                object.insert("on_at_ms".into(), Value::from(at));
            }
            Ok((device, value.to_string()))
        })
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}

pub fn env_get(home: &(impl Home + ?Sized), device: &str) -> Result<Option<String>, String> {
    let conn = open(home)?;
    conn.query_row(
        "SELECT record FROM env_before WHERE device = ?1",
        params![device],
        |r| r.get::<_, String>(0),
    )
    .optional()
    .map_err(|e| db_error(home, e))
}

pub fn env_set(
    home: &(impl Home + ?Sized),
    device: &str,
    record: Option<&str>,
) -> Result<(), String> {
    write(home, |tx| {
        match record {
            Some(record) => {
                tx.execute(
                    "INSERT INTO env_before(device, record) VALUES (?1, ?2)
                     ON CONFLICT(device) DO UPDATE SET record = excluded.record",
                    params![device, record],
                )?;
            }
            None => {
                tx.execute("DELETE FROM env_before WHERE device = ?1", params![device])?;
            }
        }
        Ok(())
    })
}

pub fn env_any(home: &(impl Home + ?Sized)) -> Result<bool, String> {
    let conn = open(home)?;
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM env_before", [], |r| r.get(0))
        .map_err(|e| db_error(home, e))?;
    Ok(count > 0)
}

pub fn token_get(
    home: &(impl Home + ?Sized),
    kind: &str,
    id: &str,
) -> Result<Option<String>, String> {
    let conn = open(home)?;
    conn.query_row(
        "SELECT token FROM tokens WHERE kind = ?1 AND id = ?2",
        params![kind, id],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| db_error(home, e))
}

pub fn token_put(
    home: &(impl Home + ?Sized),
    kind: &str,
    id: &str,
    token: &str,
) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT INTO tokens(kind, id, token, updated_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(kind, id) DO UPDATE SET token = excluded.token, updated_ms = excluded.updated_ms",
            params![kind, id, token, now],
        )?;
        Ok(())
    })
}

pub fn forks_load(home: &(impl Home + ?Sized)) -> Result<Vec<ForkRecord>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT id, of, name, number, boot_id FROM forks ORDER BY position")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ForkRecord {
                id: r.get(0)?,
                of: r.get(1)?,
                name: r.get(2)?,
                number: r.get::<_, i64>(3)? as u32,
                boot_id: r.get(4)?,
            })
        })
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}

pub fn forks_save(home: &(impl Home + ?Sized), records: &[ForkRecord]) -> Result<(), String> {
    write(home, |tx| {
        tx.execute("DELETE FROM forks", [])?;
        for (position, record) in records.iter().enumerate() {
            tx.execute(
                "INSERT INTO forks(position, id, of, name, number, boot_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    position as i64,
                    record.id,
                    record.of,
                    record.name,
                    record.number as i64,
                    record.boot_id
                ],
            )?;
        }
        Ok(())
    })
}

pub fn default_device_get(home: &(impl Home + ?Sized)) -> Result<Option<String>, String> {
    let conn = open(home)?;
    conn.query_row("SELECT device FROM default_device WHERE id = 1", [], |r| {
        r.get(0)
    })
    .optional()
    .map_err(|e| db_error(home, e))
}

pub fn default_device_set(home: &(impl Home + ?Sized), device: &str) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT INTO default_device(id, device, updated_ms) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET device = excluded.device, updated_ms = excluded.updated_ms",
            params![device, now],
        )?;
        Ok(())
    })
}

pub fn default_device_clear(home: &(impl Home + ?Sized)) -> Result<Option<String>, String> {
    let was = default_device_get(home)?;
    write(home, |tx| {
        tx.execute("DELETE FROM default_device WHERE id = 1", [])?;
        Ok(())
    })?;
    Ok(was)
}

pub fn wifi_remembered(home: &(impl Home + ?Sized)) -> Result<Vec<String>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT udid FROM wifi_remembered ORDER BY rowid")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}

pub fn wifi_remember(home: &(impl Home + ?Sized), udid: &str) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT OR IGNORE INTO wifi_remembered(udid, added_ms) VALUES (?1, ?2)",
            params![udid, now],
        )?;
        Ok(())
    })
}

pub fn wifi_forget(home: &(impl Home + ?Sized), udid: &str) -> Result<(), String> {
    write(home, |tx| {
        tx.execute("DELETE FROM wifi_remembered WHERE udid = ?1", params![udid])?;
        Ok(())
    })
}

pub fn wifi_offer_get(home: &(impl Home + ?Sized), device: &str) -> Result<Option<bool>, String> {
    let conn = open(home)?;
    conn.query_row(
        "SELECT yes FROM wifi_offers WHERE device = ?1",
        params![device],
        |r| r.get::<_, i64>(0).map(|v| v != 0),
    )
    .optional()
    .map_err(|e| db_error(home, e))
}

pub fn wifi_offer_set(home: &(impl Home + ?Sized), device: &str, yes: bool) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT OR IGNORE INTO wifi_offers(device, yes, at_ms) VALUES (?1, ?2, ?3)",
            params![device, yes as i64, now],
        )?;
        Ok(())
    })
}

pub fn wifi_pairing_get(
    home: &(impl Home + ?Sized),
    udid: &str,
) -> Result<Option<Vec<u8>>, String> {
    let conn = open(home)?;
    conn.query_row(
        "SELECT record FROM wifi_pairings WHERE udid = ?1",
        params![udid],
        |r| r.get(0),
    )
    .optional()
    .map_err(|e| db_error(home, e))
}

pub fn wifi_pairing_put(
    home: &(impl Home + ?Sized),
    udid: &str,
    record: &[u8],
) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT INTO wifi_pairings(udid, record, updated_ms) VALUES (?1, ?2, ?3)
             ON CONFLICT(udid) DO UPDATE SET record = excluded.record, updated_ms = excluded.updated_ms",
            params![udid, record, now],
        )?;
        Ok(())
    })
}

pub fn wifi_pairing_forget(home: &(impl Home + ?Sized), udid: &str) -> Result<(), String> {
    write(home, |tx| {
        tx.execute("DELETE FROM wifi_pairings WHERE udid = ?1", params![udid])?;
        Ok(())
    })
}

pub fn xctest_mark(home: &(impl Home + ?Sized), udid: &str) -> Result<(), String> {
    let now = now_ms();
    write(home, |tx| {
        tx.execute(
            "INSERT OR REPLACE INTO xctest_marks(udid, at_ms) VALUES (?1, ?2)",
            params![udid, now],
        )?;
        Ok(())
    })
}

pub fn xctest_unmark(home: &(impl Home + ?Sized), udid: &str) -> Result<(), String> {
    write(home, |tx| {
        tx.execute("DELETE FROM xctest_marks WHERE udid = ?1", params![udid])?;
        Ok(())
    })
}

pub fn xctest_is_marked(home: &(impl Home + ?Sized), udid: &str) -> bool {
    let Ok(conn) = open(home) else {
        return false;
    };
    conn.query_row(
        "SELECT 1 FROM xctest_marks WHERE udid = ?1",
        params![udid],
        |_| Ok(()),
    )
    .optional()
    .ok()
    .flatten()
    .is_some()
}

pub fn xctest_marked(home: &(impl Home + ?Sized)) -> Result<Vec<String>, String> {
    let conn = open(home)?;
    let mut stmt = conn
        .prepare("SELECT udid FROM xctest_marks ORDER BY udid")
        .map_err(|e| db_error(home, e))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| db_error(home, e))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|e| db_error(home, e))?);
    }
    Ok(out)
}
