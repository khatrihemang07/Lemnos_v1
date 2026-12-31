-- Written by the code of v0.1.0, all of it invented, and dumped with sqlite3. That release kept
-- its chat.db in WAL mode.
PRAGMA foreign_keys=OFF;
BEGIN TRANSACTION;
CREATE TABLE meta (key TEXT PRIMARY KEY, value INTEGER NOT NULL);
INSERT INTO meta VALUES('rev',27);
INSERT INTO meta VALUES('id',18);
INSERT INTO meta VALUES('queue',6);
CREATE TABLE chat (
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
INSERT INTO chat VALUES('c1','Recipes','amber','claude',NULL,'/tmp','session-amber','idle',NULL,NULL,NULL,0,1,0,1773144000000,'["amber","claude",null]');
INSERT INTO chat VALUES('c5','Fix the pretend totals','amber','claude',NULL,'/tmp',NULL,'failed',NULL,NULL,NULL,1,0,1,1773144001000,NULL);
INSERT INTO chat VALUES('c8','Draft the sample notes','amber','claude',NULL,'/tmp',NULL,'waiting','Amber reached its limit.',1773230400000,NULL,1,0,0,1773144002000,NULL);
INSERT INTO chat VALUES('c11','Index the toy library','amber','claude',NULL,'/tmp','session-toy','stopped',NULL,NULL,NULL,0,0,0,1773144003000,'["amber","claude",null]');
INSERT INTO chat VALUES('c15','Convert the made-up data','amber','claude',NULL,'/tmp',NULL,'idle',NULL,NULL,NULL,0,0,0,1773144004000,NULL);
CREATE TABLE message (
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
INSERT INTO message VALUES(2,'c1',3,'user','Sort the invented recipes',1773144000000,'r3','claude','done',0);
INSERT INTO message VALUES(4,'c1',7,'ai','Sorted by the invented marmalade.',1773144000000,'r3','claude','done',0);
INSERT INTO message VALUES(6,'c5',11,'user','Fix the pretend totals',1773144001000,'r7','claude','done',0);
INSERT INTO message VALUES(9,'c8',16,'user','Draft the sample notes',1773144002000,NULL,NULL,'sent',1);
INSERT INTO message VALUES(12,'c11',20,'user','Index the toy library',1773144003000,'r13','claude','done',0);
INSERT INTO message VALUES(14,'c11',21,'user','and the appendix',1773144003000,NULL,NULL,'sent',1);
INSERT INTO message VALUES(16,'c15',25,'user','Convert the made-up data',1773144004000,'r17','claude','done',0);
INSERT INTO message VALUES(18,'c15',27,'ai','Half an',1773144004000,'r17','claude','writing',0);
CREATE TABLE run (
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
INSERT INTO run VALUES('r3','c1','amber','claude',NULL,'Sort the invented recipes','done',NULL,1773144000000,1773144000000,'{"input":10,"cacheRead":0,"cacheWrite":0,"output":5,"usd":0.25,"estimated":false}',1,3,1,'["soup.md"]',NULL);
INSERT INTO run VALUES('r7','c5','amber','claude',NULL,'Fix the pretend totals','failed',NULL,1773144001000,1773144001000,'{"input":10,"cacheRead":0,"cacheWrite":0,"output":5,"estimated":false}',1,1,0,'[]',NULL);
INSERT INTO run VALUES('r10','c8','amber','claude',NULL,'Draft the sample notes','limited','Amber reached its limit.',1773144002000,1773144002000,NULL,0,0,0,'[]',NULL);
INSERT INTO run VALUES('r13','c11','amber','claude',NULL,'Index the toy library','stopped',NULL,1773144003000,1773144003000,NULL,1,0,0,'[]',NULL);
INSERT INTO run VALUES('r17','c15','amber','claude',NULL,'Convert the made-up data','working',NULL,1773144004000,NULL,NULL,1,1,0,'[]',NULL);
CREATE TABLE step (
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
INSERT INTO step VALUES(1,'r3','c1','a',4,1773144000000,1773144000000,0,'{"key":"a","kind":"change","label":"Edit recipes","state":"done","files":[{"path":"soup.md","added":2,"removed":1,"diff":"+leek"}]}');
INSERT INTO step VALUES(2,'r3','c1','b',5,1773144000000,1773144000000,0,'{"key":"b","kind":"run","label":"Run","state":"blocked","command":"make invented"}');
INSERT INTO step VALUES(3,'r3','c1','c',6,1773144000000,1773144000000,0,'{"key":"c","kind":"web","label":"Looked up saffron","state":"done","links":[{"title":"An example page","url":"https://example.com/"}]}');
INSERT INTO step VALUES(4,'r7','c5','a',12,1773144001000,1773144001000,0,'{"key":"a","kind":"run","label":"Test totals","state":"failed"}');
INSERT INTO step VALUES(5,'r17','c15','a',26,1773144004000,NULL,0,'{"key":"a","kind":"read","label":"Read data","state":"working"}');
CREATE INDEX message_chat ON message (chat, seq);
CREATE INDEX run_chat ON run (chat, began);
CREATE INDEX run_began ON run (began);
CREATE INDEX step_chat ON step (chat, rev);
CREATE INDEX step_made ON step (chat);
CREATE INDEX step_run ON step (run);
CREATE INDEX step_working ON step (chat)
    WHERE json_extract(report, '$.state') = 'working';
COMMIT;
PRAGMA user_version=1;
