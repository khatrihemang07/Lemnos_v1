//! A `chat.db` written before the columns added since: what is in it stays, and carries on.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::{FakeClock, FakeProfiles, FakeRunner, NOW, World};
use lemnos_chat::{ActivityQuery, ChatLibrary, ChatState, Outcome};
use rusqlite::Connection;

/// Invented: a finished chat with a session, and a stopped one holding a message.
const ROWS: &str = r#"
UPDATE meta SET value = 40 WHERE key IN ('rev', 'id');
INSERT INTO chat (id, title, profile, harness, folder, session, rest, at) VALUES
    ('c1', 'Sort recipes', 'amber', 'claude', '/tmp', 's-old', 'idle', 1000),
    ('c2', 'Fix totals', 'amber', 'claude', '/tmp', 's-two', 'stopped', 2000);
INSERT INTO message (seq, chat, rev, sender, text, at, run, state, pending) VALUES
    (2, 'c1', 2, 'user', 'Sort the recipes', 900, 'r3', 'done', 0),
    (8, 'c1', 8, 'ai', 'Sorted.', 990, 'r3', 'done', 0),
    (11, 'c2', 11, 'user', 'Fix the totals', 1900, 'r12', 'done', 0),
    (20, 'c2', 20, 'user', 'and the tax', 1950, NULL, 'sent', 1);
INSERT INTO run (id, chat, profile, harness, ask, outcome, began, ended) VALUES
    ('r3', 'c1', 'amber', 'claude', 'Sort the recipes', 'done', 900, 1000),
    ('r12', 'c2', 'amber', 'claude', 'Fix the totals', 'stopped', 1900, 2000);
INSERT INTO step (seq, run, chat, key, rev, began, report) VALUES
    (4, 'r3', 'c1', 'a', 4, 910,
     '{"key":"a","kind":"change","label":"Edit","state":"done","files":[{"path":"soup.md"}]}'),
    (5, 'r3', 'c1', 'b', 5, 920,
     '{"key":"b","kind":"run","label":"Run","state":"blocked","output":"no"}'),
    (6, 'r3', 'c1', 'c', 6, 930,
     '{"key":"c","kind":"change","label":"Edit","state":"done","files":[{"path":"soup.md"},{"path":"cake.md"}]}');
"#;

#[test]
fn an_older_database_opens_with_its_chats_runs_and_totals() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = Connection::open(data.join("chat.db")).unwrap();
    db.execute_batch(include_str!("fixtures/chat_v1.sql"))
        .unwrap();
    db.execute_batch(ROWS).unwrap();
    drop(db);

    let runner = Arc::new(FakeRunner::default());
    let open = || {
        ChatLibrary::open(
            World::config(dir.path()),
            runner.clone(),
            Arc::new(FakeProfiles::default()),
            Arc::new(FakeClock {
                now: NOW.into(),
                offset: 0.into(),
            }),
            |_| {},
        )
        .unwrap()
    };
    let library = open();
    assert_eq!(library.notice(), None);
    assert_eq!(library.list(false).unwrap().len(), 2);
    let first = library.chat("c1", None).unwrap();
    assert_eq!(first.messages.len(), 2);
    assert_eq!(first.steps.len(), 3);
    let run = &first.runs[0];
    assert_eq!(run.outcome, Outcome::Done);
    assert_eq!((run.steps, run.blocked), (3, 1));
    let mut files = run.files.clone();
    files.sort();
    assert_eq!(files, ["cake.md", "soup.md"]);
    assert_eq!(
        library.chat("c2", None).unwrap().chat.state,
        ChatState::Stopped
    );

    // Its sessions are still resumed, and a run from before counts as having reached the tool.
    library.carry_on("c2").unwrap();
    let request = runner.last().request.clone();
    assert_eq!(request.session.as_deref(), Some("s-two"));
    assert_eq!(
        request.prompt,
        "and the tax\n\nCarry on from where it stopped."
    );
    runner.last().done();
    // And it takes what was added since, such as a skill.
    let send = lemnos_chat::Send {
        chat: Some("c2".into()),
        text: "/tdd the tax".into(),
        skill: Some("tdd".into()),
        ..lemnos_chat::Send::default()
    };
    library.send(send).unwrap();
    assert_eq!(runner.last().request.prompt, "/tdd the tax");
    runner.last().done();
    drop(library);
    // It can give space back from now on.
    let db = Connection::open(data.join("chat.db")).unwrap();
    let vacuum: i64 = db
        .query_row("PRAGMA auto_vacuum", [], |row| row.get(0))
        .unwrap();
    assert_eq!(vacuum, 2);
    // And it opens again.
    assert_eq!(open().chat("c1", None).unwrap().runs[0].steps, 3);
}

#[test]
fn a_database_of_the_first_release_can_be_searched_and_filtered() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = Connection::open(data.join("chat.db")).unwrap();
    db.execute_batch(include_str!("fixtures/chat_v010.sql"))
        .unwrap();
    db.execute_batch(ROWS).unwrap();
    // As that release kept them.
    db.execute_batch(
        "UPDATE run SET started = 1;
         UPDATE run SET steps = 3, blocked = 1, files = '[\"soup.md\",\"cake.md\"]' WHERE id = 'r3';",
    )
    .unwrap();
    drop(db);
    let library = ChatLibrary::open(
        World::config(dir.path()),
        Arc::new(FakeRunner::default()),
        Arc::new(FakeProfiles::default()),
        Arc::new(FakeClock {
            now: NOW.into(),
            offset: 0.into(),
        }),
        |_| {},
    )
    .unwrap();
    let page = library.activity(&ActivityQuery::default()).unwrap();
    let counts: Vec<_> = page.counts.values().copied().collect();
    assert_eq!(counts, [2, 1, 1, 0, 1]);
    for words in ["Sorted.", "cake.md", "Recipes"] {
        let query = ActivityQuery {
            search: Some(words.into()),
            ..ActivityQuery::default()
        };
        let found = library.activity(&query).unwrap();
        assert_eq!(found.runs.len(), 1, "{words}");
    }
}
