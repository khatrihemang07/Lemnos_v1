//! What is deleted or trimmed leaves the disk, and what steps printed is not indexed.
#![allow(clippy::unwrap_used)]

mod common;

use std::fmt::Write;

use common::{DAY, World, step, until};
use lemnos_chat::{ActivityQuery, FileChange, Link, Retention, RunEvent, StepKind, StepState};

/// Words that differ each time, so that neither pages nor an index can share them.
fn words(seed: u64, length: usize) -> String {
    let mut state = seed + 1;
    let mut text = String::new();
    while text.len() < length {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let _ = write!(text, "{:x} ", state >> 32);
    }
    text
}

/// A chat whose steps are large in what is indexed and in what is trimmed.
fn filled(world: &World, seed: u64) -> String {
    let chat = world.start("Fill");
    for n in 0..300 {
        let mut report = step(&n.to_string(), StepKind::Run, StepState::Done, "ran");
        report.command = Some(words(seed + n, 1000));
        report.output = Some(words(seed + 1000 + n, 16_000));
        world.runner.last().emit(RunEvent::Step { step: report });
    }
    world.runner.last().done();
    chat
}

/// What the database takes on disk.
fn size(world: &World) -> u64 {
    ["chat.db", "chat.db-wal"]
        .iter()
        .filter_map(|name| std::fs::metadata(world.dir.path().join("data").join(name)).ok())
        .map(|file| file.len())
        .sum()
}

#[test]
fn a_deleted_chat_gives_its_space_back_while_a_run_is_live() {
    let world = World::new();
    let gone = filled(&world, 0);
    filled(&world, 100_000);
    world.start("still working");
    let live = world.runner.last();
    let before = size(&world);
    world.lib().delete(&gone).unwrap();
    let mut n = 0;
    until("the file has shrunk", || {
        n += 1;
        let report = step(&n.to_string(), StepKind::Read, StepState::Done, "live");
        let began = std::time::Instant::now();
        live.emit(RunEvent::Step { step: report });
        assert!(began.elapsed().as_millis() < 500, "a step waited");
        size(&world) < before * 2 / 3
    });
}

#[test]
fn trimmed_steps_give_their_space_back() {
    let world = World::new();
    filled(&world, 0);
    let before = size(&world);
    world.advance(100 * DAY);
    world.lib().set_retention(Retention::Days90).unwrap();
    until("the file has shrunk", || size(&world) < before / 2);
}

#[test]
fn search_finds_what_people_look_for_and_not_what_was_printed() {
    let world = World::new();
    world.start("Look");
    let run = world.runner.run(0);
    let mut report = step(
        "1",
        StepKind::Change,
        StepState::Done,
        "Edited the albatross",
    );
    report.command = Some("make bittern".into());
    report.output = Some("curlew".into());
    report.thinking = Some("dunlin".into());
    report.files = Some(vec![FileChange {
        path: "src/egret.rs".into(),
        diff: Some("+fulmar".into()),
        ..FileChange::default()
    }]);
    report.links = Some(vec![Link {
        title: "Gannet".into(),
        url: "https://example.com/heron".into(),
    }]);
    run.emit(RunEvent::Step { step: report });
    run.emit(RunEvent::Answer {
        text: "The ibis.".into(),
    });
    run.done();
    let count = |words: &str| {
        let query = ActivityQuery {
            search: Some(words.into()),
            ..ActivityQuery::default()
        };
        world.lib().activity(&query).unwrap().runs.len()
    };
    for found in ["albatross", "bittern", "egret", "gannet", "heron", "ibis"] {
        assert_eq!(count(found), 1, "{found}");
    }
    for printed in ["curlew", "dunlin", "fulmar"] {
        assert_eq!(count(printed), 0, "{printed}");
    }
}
