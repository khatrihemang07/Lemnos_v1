//! The upgrade of a `chat.db` that v0.1.0 wrote: nothing is lost, also when the app is killed in
//! the middle of it, and a long history takes seconds.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::{FakeClock, FakeProfiles, FakeRunner, NOW, World};
use lemnos_chat::{ActivityQuery, ChatLibrary, ChatState, Outcome};
use rusqlite::Connection;

/// The folder a child process is to open.
const CHILD: &str = "LEMNOS_TEST_UPGRADE";
/// Where a debug build dies, as `db.rs` names its stages.
const STAGES: &[&str] = &[
    "tables",
    "columns-inside",
    "columns",
    "index-inside",
    "indexed",
    "vacuumed",
];

/// An invented history as that release left it, with `more` finished runs on top.
fn written(dir: &Path, more: u32) {
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let db = Connection::open(data.join("chat.db")).unwrap();
    db.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
        .unwrap();
    db.execute_batch(include_str!("fixtures/chat_v010_used.sql"))
        .unwrap();
    if more == 0 {
        return;
    }
    db.execute_batch(&format!(
        r"BEGIN;
        CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS
            (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < {more}) SELECT i FROM n;
        INSERT INTO chat (id, title, profile, harness, folder, rest, at)
            SELECT 'c' || (1000 + i), 'Invented chat ' || i, 'amber', 'claude', '/tmp', 'idle', i FROM n;
        INSERT INTO run (id, chat, profile, harness, ask, outcome, began, ended, started, steps)
            SELECT 'r' || (1000 + i), 'c' || (1000 + i), 'amber', 'claude', 'Invented ask ' || i,
                'done', i, i, 1, 5 FROM n;
        INSERT INTO message (chat, rev, sender, text, at, run, state)
            SELECT 'c' || (1000 + i), 27, 'ai', 'quince ' || i || replace(hex(zeroblob(1000)), '00', ' word'),
                i, 'r' || (1000 + i), 'done' FROM n;
        INSERT INTO step (run, chat, key, rev, began, ended, report)
            SELECT 'r' || (1000 + n.i), 'c' || (1000 + n.i), k.key, 27, n.i, n.i,
                json_object('key', k.key, 'kind', 'run', 'label', 'Invented step', 'state', 'done',
                    'command', 'make sample')
            FROM n, (SELECT '1' AS key UNION SELECT '2' UNION SELECT '3' UNION SELECT '4'
                UNION SELECT '5') k;
        UPDATE meta SET value = 100000 WHERE key = 'id';
        COMMIT;"
    ))
    .unwrap();
}

fn open(dir: &Path, runner: &Arc<FakeRunner>) -> ChatLibrary {
    ChatLibrary::open(
        World::config(dir),
        runner.clone(),
        Arc::new(FakeProfiles::default()),
        Arc::new(FakeClock {
            now: NOW.into(),
            offset: 0.into(),
        }),
        |_| {},
    )
    .unwrap()
}

/// Everything that release held is there.
fn all_there(dir: &Path, more: u32) {
    let runner = Arc::new(FakeRunner::default());
    let library = open(dir, &runner);
    assert_eq!(library.notice(), None);
    let listed = library.list(false).unwrap().len() + library.list(true).unwrap().len();
    assert_eq!(listed, 5 + more as usize);
    let first = library.chat("c1", None).unwrap();
    assert_eq!(
        (first.chat.title.as_str(), first.chat.pinned),
        ("Recipes", true)
    );
    assert_eq!(first.messages.len(), 2);
    assert_eq!(first.messages[1].text, "Sorted by the invented marmalade.");
    assert_eq!(first.steps.len(), 3);
    let run = &first.runs[0];
    assert_eq!((run.outcome, run.steps, run.blocked), (Outcome::Done, 3, 1));
    assert_eq!(run.files, ["soup.md"]);
    assert_eq!(run.usage.as_ref().unwrap().usd, Some(0.25));
    for (chat, state) in [
        ("c5", ChatState::Failed),
        ("c8", ChatState::Waiting),
        ("c11", ChatState::Stopped),
        ("c15", ChatState::Interrupted),
    ] {
        assert_eq!(
            library.chat(chat, None).unwrap().chat.state,
            state,
            "{chat}"
        );
    }
    assert!(library.list(true).unwrap().iter().any(|c| c.id == "c5"));
    let half = library.chat("c15", None).unwrap();
    assert_eq!(half.messages[1].text, "Half an");
    for words in [
        "marmalade",
        "saffron",
        "make invented",
        "soup.md",
        "Recipes",
        "Half an",
    ] {
        let query = ActivityQuery {
            search: Some(words.into()),
            ..ActivityQuery::default()
        };
        assert_eq!(library.activity(&query).unwrap().runs.len(), 1, "{words}");
    }
    let counts: Vec<_> = library
        .activity(&ActivityQuery::default())
        .unwrap()
        .counts
        .into_values()
        .collect();
    // All, files, commands, web, trouble.
    assert_eq!(counts, [5 + more, 1, 2 + more, 1, 4]);
    // The session is still resumed, and what was held goes with it.
    library.carry_on("c11").unwrap();
    let request = runner.last().request.clone();
    assert_eq!(request.session.as_deref(), Some("session-toy"));
    assert!(request.prompt.starts_with("and the appendix"));
    library.shutdown(Duration::from_secs(1));
    let db = Connection::open(dir.join("data/chat.db")).unwrap();
    let pragma = |name: &str| -> i64 {
        db.query_row(&format!("PRAGMA {name}"), [], |r| r.get(0))
            .unwrap()
    };
    assert_eq!(pragma("auto_vacuum"), 2);
}

/// Opens the folder it is given, for the tests to kill. Nothing on its own.
#[test]
fn child() {
    if let Some(dir) = std::env::var_os(CHILD) {
        drop(open(Path::new(&dir), &Arc::default()));
    }
}

fn start_child(dir: &Path, stage: &str) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child"])
        .env(CHILD, dir)
        .env("LEMNOS_KILL_AT", stage)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn a_database_of_the_first_release_keeps_everything() {
    let dir = tempfile::tempdir().unwrap();
    written(dir.path(), 0);
    all_there(dir.path(), 0);
}

#[test]
fn killed_at_each_stage_of_the_upgrade_it_opens_again_with_everything() {
    for stage in STAGES {
        let dir = tempfile::tempdir().unwrap();
        written(dir.path(), 0);
        let died = start_child(dir.path(), stage).wait().unwrap();
        assert!(!died.success(), "{stage} was never reached");
        all_there(dir.path(), 0);
    }
}

#[test]
fn a_long_history_is_upgraded_in_seconds_also_after_being_killed_at_any_moment() {
    let dir = tempfile::tempdir().unwrap();
    written(dir.path(), 2000);
    let began = Instant::now();
    drop(open(dir.path(), &Arc::default()));
    let took = began.elapsed();
    println!("2,000 runs upgraded in {took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    for eighth in 1..8 {
        let dir = tempfile::tempdir().unwrap();
        written(dir.path(), 2000);
        let mut child = start_child(dir.path(), "");
        std::thread::sleep(took * eighth / 8);
        // Already done is as good.
        let _ = child.kill();
        child.wait().unwrap();
        all_there(dir.path(), 2000);
    }
}
