//! Opening `chat.db`. One that cannot be read is moved aside and a new one started; one written
//! by a newer Lemnos is left alone.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode};

use crate::{Error, Result};

const VERSION: i64 = 1;
const BUSY: Duration = Duration::from_secs(1);
const FILE: &str = "chat.db";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
INSERT OR IGNORE INTO meta VALUES ('rev', 0), ('id', 0), ('queue', 0);
CREATE TABLE IF NOT EXISTS chat (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    profile TEXT NOT NULL,
    harness TEXT NOT NULL,
    model TEXT,
    folder TEXT NOT NULL,
    session TEXT,
    rest TEXT NOT NULL,
    reason TEXT,
    resets_at INTEGER,
    queued INTEGER,
    unread INTEGER NOT NULL DEFAULT 0,
    pinned INTEGER NOT NULL DEFAULT 0,
    archived INTEGER NOT NULL DEFAULT 0,
    at INTEGER NOT NULL,
    session_for TEXT
);
CREATE TABLE IF NOT EXISTS message (
    seq INTEGER PRIMARY KEY,
    chat TEXT NOT NULL,
    rev INTEGER NOT NULL,
    sender TEXT NOT NULL,
    text TEXT NOT NULL,
    at INTEGER NOT NULL,
    run TEXT,
    harness TEXT,
    state TEXT NOT NULL,
    pending INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS message_chat ON message (chat, seq);
CREATE TABLE IF NOT EXISTS run (
    id TEXT PRIMARY KEY,
    chat TEXT NOT NULL,
    profile TEXT NOT NULL,
    harness TEXT NOT NULL,
    model TEXT,
    ask TEXT NOT NULL,
    outcome TEXT NOT NULL,
    reason TEXT,
    began INTEGER NOT NULL,
    ended INTEGER,
    usage TEXT,
    started INTEGER NOT NULL DEFAULT 0,
    steps INTEGER NOT NULL DEFAULT 0,
    blocked INTEGER NOT NULL DEFAULT 0,
    files TEXT NOT NULL DEFAULT '[]',
    processes TEXT
);
CREATE INDEX IF NOT EXISTS run_chat ON run (chat, began);
CREATE INDEX IF NOT EXISTS run_began ON run (began);
CREATE TABLE IF NOT EXISTS step (
    seq INTEGER PRIMARY KEY,
    run TEXT NOT NULL,
    chat TEXT NOT NULL,
    key TEXT NOT NULL,
    rev INTEGER NOT NULL,
    began INTEGER NOT NULL,
    ended INTEGER,
    trimmed INTEGER NOT NULL DEFAULT 0,
    report TEXT NOT NULL,
    UNIQUE (run, key)
);
CREATE INDEX IF NOT EXISTS step_chat ON step (chat, rev);
CREATE INDEX IF NOT EXISTS step_made ON step (chat);
CREATE INDEX IF NOT EXISTS step_run ON step (run);
CREATE INDEX IF NOT EXISTS step_working ON step (chat)
    WHERE json_extract(report, '$.state') = 'working';
PRAGMA user_version = 1;
";

/// Columns added since the tables were first written.
const ADDED: &[(&str, &str, &str)] = &[
    ("run", "started", "INTEGER NOT NULL DEFAULT 0"),
    ("chat", "session_for", "TEXT"),
    ("run", "steps", "INTEGER NOT NULL DEFAULT 0"),
    ("run", "blocked", "INTEGER NOT NULL DEFAULT 0"),
    ("run", "files", "TEXT NOT NULL DEFAULT '[]'"),
    ("run", "processes", "TEXT"),
];

/// The totals of runs stored before their rows kept them.
const TOTALS: &str = "UPDATE run SET
    steps = (SELECT count(*) FROM step s WHERE s.run = run.id),
    blocked = (SELECT count(*) FROM step s WHERE s.run = run.id
        AND json_extract(s.report, '$.state') = 'blocked'),
    files = (SELECT json_group_array(path) FROM (
        SELECT DISTINCT json_extract(f.value, '$.path') AS path
        FROM step s, json_each(s.report, '$.files') f WHERE s.run = run.id LIMIT 200))";

fn add_columns(db: &Connection) -> rusqlite::Result<()> {
    // All of them and what fills them, or none.
    let transaction = db.unchecked_transaction()?;
    for (table, column, kind) in ADDED {
        let there: bool = db.query_row(
            "SELECT EXISTS (SELECT 1 FROM pragma_table_info(?1) WHERE name = ?2)",
            [table, column],
            |row| row.get(0),
        )?;
        if !there {
            db.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {kind}"))?;
            match *column {
                // What ran before this was noted is taken to have reached the tool.
                "started" => db.execute_batch("UPDATE run SET started = 1")?,
                // The last of the three totals, so that all are there to be filled.
                "files" => db.execute_batch(TOTALS)?,
                _ => {}
            }
        }
    }
    transaction.commit()
}

/// Every column that is used.
const PROBE: &str = "SELECT c.id, c.title, c.profile, c.harness, c.model, c.folder, c.session,
    c.rest, c.reason, c.resets_at, c.queued, c.unread, c.pinned, c.archived, c.at, c.session_for, m.seq, m.chat,
    m.rev, m.sender, m.text, m.at, m.run, m.harness, m.state, m.pending, r.id, r.chat, r.profile,
    r.harness, r.model, r.ask, r.outcome, r.reason, r.began, r.ended, r.usage, r.started, r.steps, r.blocked, r.files, r.processes, s.seq, s.run,
    s.chat, s.key, s.rev, s.began, s.ended, s.trimmed, s.report, x.key, x.value
    FROM chat c, message m, run r, step s, meta x LIMIT 0";

enum Fail {
    Newer,
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for Fail {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error)
    }
}

fn connect(path: &Path) -> std::result::Result<Connection, Fail> {
    let db = Connection::open(path)?;
    db.busy_timeout(BUSY)?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version > VERSION {
        return Err(Fail::Newer);
    }
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA secure_delete = ON; PRAGMA synchronous = NORMAL")?;
    db.execute_batch(SCHEMA)?;
    add_columns(&db)?;
    db.prepare(PROBE)?;
    let check: String = db.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if check == "ok" {
        Ok(db)
    } else {
        Err(Fail::Sql(rusqlite::Error::InvalidQuery))
    }
}

/// Renames the database and its companions out of the way.
fn set_aside(dir: &Path) -> std::io::Result<String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut name = format!("chat.damaged-{stamp}.db");
    let mut n = 1;
    while dir.join(&name).exists() {
        n += 1;
        name = format!("chat.damaged-{stamp}-{n}.db");
    }
    fs::rename(dir.join(FILE), dir.join(&name))?;
    for suffix in ["-wal", "-shm"] {
        let beside = dir.join(format!("{FILE}{suffix}"));
        if beside.exists() {
            fs::rename(beside, dir.join(format!("{name}{suffix}")))?;
        }
    }
    Ok(name)
}

fn storage(cause: impl std::fmt::Display) -> Error {
    Error::Storage(cause.to_string())
}

fn refused(fail: Fail) -> Error {
    match fail {
        Fail::Newer => Error::Refused(
            "Chats were saved by a newer Lemnos, so they are not opened by this one.".to_owned(),
        ),
        Fail::Sql(e) => storage(e),
    }
}

/// The database, and what the user should be told.
pub(crate) fn open(dir: &Path) -> Result<(Connection, Option<String>)> {
    fs::create_dir_all(dir).map_err(storage)?;
    let path = dir.join(FILE);
    match connect(&path) {
        Ok(db) => Ok((db, None)),
        Err(Fail::Sql(e))
            if !matches!(
                e.sqlite_error_code(),
                Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked | ErrorCode::DiskFull)
            ) =>
        {
            let aside = set_aside(dir).map_err(storage)?;
            let db = connect(&path).map_err(refused)?;
            let notice = format!(
                "Chats could not be read, so a new list was started. The old file was kept as {aside}."
            );
            Ok((db, Some(notice)))
        }
        Err(fail) => Err(refused(fail)),
    }
}
