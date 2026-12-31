//! Opening `chat.db`. One that cannot be read is moved aside and a new one started; one written
//! by a newer Lemnos is left alone.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, ErrorCode};

use crate::{Error, Result, search};

const VERSION: i64 = 1;
/// What `PRAGMA auto_vacuum` calls giving pages back on request.
const INCREMENTAL: i64 = 2;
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
    pending INTEGER NOT NULL DEFAULT 0,
    skill TEXT
);
CREATE INDEX IF NOT EXISTS message_chat ON message (chat, seq);
CREATE INDEX IF NOT EXISTS message_rev ON message (chat, rev);
CREATE INDEX IF NOT EXISTS message_run ON message (run);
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
    processes TEXT,
    changed INTEGER NOT NULL DEFAULT 0,
    commands INTEGER NOT NULL DEFAULT 0,
    web INTEGER NOT NULL DEFAULT 0,
    failed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS run_chat ON run (chat, began);
CREATE INDEX IF NOT EXISTS run_began ON run (began);
CREATE INDEX IF NOT EXISTS run_ended ON run (ended);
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
CREATE TABLE IF NOT EXISTS open_tool (processes TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS search USING fts5 (
    text, content = '', contentless_delete = 1, tokenize = 'trigram'
);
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
    ("run", "changed", "INTEGER NOT NULL DEFAULT 0"),
    ("run", "commands", "INTEGER NOT NULL DEFAULT 0"),
    ("run", "web", "INTEGER NOT NULL DEFAULT 0"),
    ("run", "failed", "INTEGER NOT NULL DEFAULT 0"),
    ("message", "skill", "TEXT"),
    ("run", "asks", "TEXT"),
    ("run", "why", "TEXT"),
];

/// What Activity filters by, for runs stored before their rows said it.
const FLAGS: &str = "UPDATE run SET
    changed = EXISTS (SELECT 1 FROM step s WHERE s.run = run.id
        AND (json_extract(s.report, '$.kind') = 'change'
             OR json_array_length(s.report, '$.files') > 0)),
    commands = EXISTS (SELECT 1 FROM step s WHERE s.run = run.id
        AND (json_extract(s.report, '$.kind') = 'run'
             OR json_extract(s.report, '$.command') IS NOT NULL)),
    web = EXISTS (SELECT 1 FROM step s WHERE s.run = run.id
        AND json_extract(s.report, '$.kind') = 'web'),
    failed = (SELECT count(*) FROM step s WHERE s.run = run.id
        AND json_extract(s.report, '$.state') = 'failed')";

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
                "failed" => db.execute_batch(FLAGS)?,
                _ => {}
            }
        }
    }
    reached("columns-inside");
    transaction.commit()
}

/// Puts what was stored before there was a search index into it, once.
fn index(db: &Connection) -> rusqlite::Result<()> {
    let done: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM meta WHERE key = 'indexed')",
        [],
        |row| row.get(0),
    )?;
    if done {
        return Ok(());
    }
    let transaction = db.unchecked_transaction()?;
    let mut steps = db.prepare("SELECT seq, run, report FROM step")?;
    let mut rows = steps.query([])?;
    while let Some(row) = rows.next()? {
        let report: String = row.get(2)?;
        if let Ok(report) = serde_json::from_str(&report) {
            search::step(db, &row.get::<_, String>(1)?, row.get(0)?, &report)?;
        }
    }
    let runs: Vec<String> = db
        .prepare("SELECT id FROM run")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for run in runs {
        search::answers(db, &run)?;
    }
    db.execute("INSERT INTO meta VALUES ('indexed', 1)", [])?;
    reached("index-inside");
    transaction.commit()
}

/// A stage of opening. For the upgrade's tests, a debug build dies at the one named, as if killed.
fn reached(stage: &str) {
    #[cfg(debug_assertions)]
    if std::env::var("LEMNOS_KILL_AT").is_ok_and(|at| at == stage) {
        std::process::abort();
    }
    let _ = stage;
}

/// A second connection, to ask on while the first one writes.
pub(crate) fn reader(dir: &Path) -> Result<Connection> {
    let db = Connection::open(dir.join(FILE)).map_err(storage)?;
    db.busy_timeout(BUSY).map_err(storage)?;
    db.execute_batch("PRAGMA query_only = ON; PRAGMA cache_size = -16384")
        .map_err(storage)?;
    Ok(db)
}

/// Every column that is used.
const PROBE: &str = "SELECT c.id, c.title, c.profile, c.harness, c.model, c.folder, c.session,
    c.rest, c.reason, c.resets_at, c.queued, c.unread, c.pinned, c.archived, c.at, c.session_for, m.seq, m.chat,
    m.rev, m.sender, m.text, m.at, m.run, m.harness, m.state, m.pending, m.skill, r.id, r.chat, r.profile,
    r.harness, r.model, r.ask, r.outcome, r.reason, r.began, r.ended, r.usage, r.started, r.steps, r.blocked, r.files, r.processes, r.changed, r.commands, r.web, r.failed, r.asks, r.why, s.seq, s.run,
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
    // Takes hold on a database that is still empty; an older one is rewritten below.
    db.execute_batch("PRAGMA auto_vacuum = INCREMENTAL")?;
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    // The log is cut back once what it holds is in the database.
    db.query_row("PRAGMA journal_size_limit = 1048576", [], |_| Ok(()))?;
    db.execute_batch("PRAGMA secure_delete = ON; PRAGMA synchronous = NORMAL")?;
    db.execute_batch(SCHEMA)?;
    reached("tables");
    add_columns(&db)?;
    reached("columns");
    index(&db)?;
    reached("indexed");
    let vacuum: i64 = db.query_row("PRAGMA auto_vacuum", [], |row| row.get(0))?;
    if vacuum != INCREMENTAL {
        // Once. Without room for it, what is deleted stays in the file until a later launch.
        let _ = db.execute_batch("VACUUM");
    }
    reached("vacuumed");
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
