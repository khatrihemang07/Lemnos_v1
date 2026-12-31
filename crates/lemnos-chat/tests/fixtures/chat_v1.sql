-- chat.db as it was first written, before the columns added since.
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
    at INTEGER NOT NULL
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
    usage TEXT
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
PRAGMA user_version = 1;
