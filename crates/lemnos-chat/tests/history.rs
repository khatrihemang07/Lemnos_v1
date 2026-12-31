//! What is asked about the past: `after`, the change callback, Activity, Analysis, trimming,
//! deleting and exporting.
#![allow(clippy::unwrap_used, clippy::float_cmp)]

mod common;

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use common::{DAY, NOW, World, step, until, usage};
use lemnos_chat::{
    ActivityFilter, ActivityQuery, ChatLibrary, ChatState, Ending, FileChange, Harness, Retention,
    RunEvent, StepKind, StepState,
};
use serde_json::json;

#[test]
fn asking_after_a_rev_misses_nothing_under_concurrent_writes() {
    let world = World::new();
    let chat = world.start("Do a lot");
    let run = world.runner.run(0);
    let library = world.library.as_ref().unwrap();
    let mut messages = BTreeMap::new();
    let mut steps = BTreeMap::new();
    let mut rev = 0;
    let mut ask = |library: &ChatLibrary| {
        loop {
            let view = library.chat(&chat, Some(rev)).unwrap();
            assert!(view.rev >= rev);
            rev = view.rev;
            messages.extend(view.messages.into_iter().map(|m| (m.id.clone(), m)));
            steps.extend(view.steps.into_iter().map(|s| (s.id.clone(), s)));
            if !view.more {
                break;
            }
        }
    };
    std::thread::scope(|scope| {
        let writers: Vec<_> = (0..4)
            .map(|w| {
                let run = run.clone();
                scope.spawn(move || {
                    for n in 0..60 {
                        let key = format!("{w}-{n}");
                        for state in [StepState::Working, StepState::Done] {
                            let step = step(&key, StepKind::Run, state, "work");
                            run.emit(RunEvent::Step { step });
                        }
                        run.text("word ");
                        if n % 20 == 0 {
                            run.emit(RunEvent::Answer {
                                text: format!("answer {key}"),
                            });
                        }
                    }
                })
            })
            .collect();
        while writers.iter().any(|w| !w.is_finished()) {
            ask(library);
        }
    });
    run.done();
    ask(library);
    let all = library.chat(&chat, None).unwrap();
    // Ids are `s<number>`, in the order the steps were made.
    let mut held: Vec<_> = steps.into_values().collect();
    held.sort_by_key(|s| s.id[1..].parse::<u64>().unwrap());
    assert!(all.older);
    assert_eq!(all.steps, held[held.len() - all.steps.len()..]);
    assert_eq!(held.len(), 240);
    assert_eq!(messages.len(), all.messages.len());
    for message in &all.messages {
        assert_eq!(&messages[&message.id], message);
    }
    assert!(
        library
            .chat(&chat, Some(all.rev))
            .unwrap()
            .messages
            .is_empty()
    );
}

#[test]
fn changes_are_told_grouped_at_once_for_state_and_the_last_one_is_not_lost() {
    let world = World::new();
    let chat = world.start("x");
    until("the start is told", || {
        !world.changes.lock().unwrap().is_empty()
    });
    std::thread::sleep(Duration::from_millis(300));
    world.changes.lock().unwrap().clear();

    let run = world.runner.run(0);
    let began = Instant::now();
    let mut n = 0;
    while began.elapsed() < Duration::from_millis(1100) {
        n += 1;
        let step = step(&format!("{n}"), StepKind::Read, StepState::Done, "Read");
        run.emit(RunEvent::Step { step });
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(400));
    let told = world.changes.lock().unwrap().len();
    assert!((3..=7).contains(&told), "told {told} times of {n} steps");

    let state = Instant::now();
    world.lib().pin(&chat, true).unwrap();
    until("the pin is told", || {
        world.changes.lock().unwrap().len() > told
    });
    assert!(state.elapsed() < Duration::from_millis(150));
    assert_eq!(world.changes.lock().unwrap().last().unwrap().chats, [chat]);
}

#[test]
fn held_words_are_stored_and_told_without_another_report() {
    let world = World::new();
    let chat = world.start("x");
    let run = world.runner.run(0);
    run.text("one ");
    run.text("two");
    until("the words are stored", || {
        world
            .lib()
            .chat(&chat, None)
            .unwrap()
            .messages
            .last()
            .unwrap()
            .text
            == "one two"
    });
}

fn files(path: &str) -> Vec<FileChange> {
    vec![FileChange {
        path: path.into(),
        added: Some(2),
        removed: None,
        diff: Some("+needle_in_diff".into()),
    }]
}

#[test]
fn activity_filters_searches_and_pages() {
    let world = World::new();
    let first = world.start("Fix the totals");
    let run = world.runner.run(0);
    let mut edit = step("1", StepKind::Change, StepState::Done, "Edited totals.ts");
    edit.files = Some(files("src/totals.ts"));
    run.emit(RunEvent::Step { step: edit });
    let mut ran = step("2", StepKind::Run, StepState::Blocked, "Ran the tests");
    ran.command = Some("pnpm test 100%".into());
    run.emit(RunEvent::Step { step: ran });
    run.done();
    world.advance(1000);
    world.start("Look something up");
    let run = world.runner.run(1);
    run.emit(RunEvent::Step {
        step: step("1", StepKind::Web, StepState::Done, "Searched the web"),
    });
    run.end(Ending::Failed);

    let ask = |filter, search: Option<&str>| {
        world
            .lib()
            .activity(&ActivityQuery {
                filter: Some(filter),
                search: search.map(Into::into),
                before: None,
            })
            .unwrap()
    };
    let all = ask(ActivityFilter::All, None);
    assert_eq!(all.runs.len(), 2);
    assert_eq!(all.runs[0].title, "Look something up");
    let counts: Vec<_> = all.counts.values().copied().collect();
    assert_eq!(counts, [2, 1, 1, 1, 2]);
    let changed = &ask(ActivityFilter::Files, None).runs;
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].files, ["src/totals.ts"]);
    assert_eq!((changed[0].blocked, changed[0].steps), (1, 2));
    for words in ["TOTALS", "src/total", "100%", "pnpm"] {
        let found = ask(ActivityFilter::All, Some(words));
        assert_eq!(found.runs.len(), 1, "{words}");
        assert_eq!(found.runs[0].chat, first, "{words}");
    }
    assert!(ask(ActivityFilter::All, Some("kind")).runs.is_empty());

    let chat = world.start("many");
    for _ in 0..60 {
        world.advance(1000);
        world.runner.last().done();
        world.say(&chat, "again");
    }
    let page = world.lib().activity(&ActivityQuery::default()).unwrap();
    assert!(page.more);
    assert_eq!(page.runs.len(), 50);
    let rest = world
        .lib()
        .query("activity", json!({ "before": page.runs[49].began }))
        .unwrap();
    assert_eq!(rest["runs"].as_array().unwrap().len(), 13);
    assert_eq!(rest["more"], false);
    assert_eq!(rest["counts"]["all"], 63);

    let view = world.lib().run(&page.runs[0].id, None).unwrap();
    assert_eq!(view.run.chat, chat);
}

/// One ended run, begun at `at`.
fn a_run(world: &World, at: i64, profile: &str, cost: Option<f64>, estimated: bool, took: i64) {
    world.clock.now.store(at, Ordering::SeqCst);
    world
        .lib()
        .act("send", json!({ "text": "job", "profile": profile }))
        .unwrap();
    let run = world.runner.last();
    run.emit(usage(cost, estimated));
    world.advance(took);
    if cost.is_none() {
        run.emit(RunEvent::Ended {
            outcome: Ending::Failed,
            reason: Some("No network".into()),
        });
    } else {
        run.done();
    }
}

#[test]
fn analysis_sums_given_estimated_and_missing_costs_by_local_day() {
    let world = World::new();
    // Local time is five hours behind UTC: 03:00 UTC on the 10th is still the 9th.
    world.clock.offset.store(-5 * 3_600_000, Ordering::SeqCst);
    let early = NOW - 9 * 3_600_000;
    a_run(&world, early, "amber", Some(1.0), false, 1000);
    a_run(&world, NOW, "amber", Some(0.5), false, 3000);
    a_run(&world, NOW, "birch", Some(0.25), true, 9000);
    a_run(&world, NOW, "cedar", None, false, 100);
    a_run(&world, NOW - 7 * DAY, "amber", Some(4.0), true, 10);
    a_run(&world, NOW - 20 * DAY, "amber", Some(99.0), false, 10);
    world.clock.now.store(NOW, Ordering::SeqCst);

    let week = world.lib().analysis(7, None, None).unwrap();
    assert_eq!(week.days.len(), 7);
    assert_eq!(week.days[6].day, "2026-03-10");
    assert_eq!(week.days[5].day, "2026-03-09");
    assert_eq!(week.days[5].by_harness[&Harness::Claude], 1.0);
    assert_eq!(week.days[6].by_harness[&Harness::Claude], 0.5);
    let today = &week.days[6];
    assert_eq!(today.runs_by[&Harness::Claude], 1);
    assert_eq!(today.runs_by[&Harness::CommandCode], 1);
    assert_eq!(today.unpriced_by.get(&Harness::Claude), None);
    assert_eq!(today.unpriced_by[&Harness::CommandCode], 1);
    assert_eq!(week.usd, Some(1.75));
    assert_eq!(week.previous_usd, Some(4.0));
    assert!(week.estimated);
    assert_eq!(week.unpriced, 1);
    let claude = &week.harnesses[0];
    assert_eq!((claude.runs, claude.finished), (2, 2));
    assert_eq!(claude.median_ms, Some(2000));
    assert_eq!(claude.usd_per_run, Some(0.75));
    assert_eq!(week.harnesses[2].usd_per_run, None);
    assert_eq!(week.failures[0].reason, "No network");
    assert_eq!(week.failures[0].runs, 1);
    assert_eq!(week.longest[0].harness, Harness::Codex);

    let only = world
        .lib()
        .analysis(30, Some(Harness::Claude), None)
        .unwrap();
    assert_eq!(only.usd, Some(104.5));
    assert!(only.failures.is_empty());
    assert_eq!(only.previous_usd, None);
    assert_eq!((week.days[5].runs, week.days[6].runs), (1, 3));
    assert_eq!(week.failures[0].by_harness[&Harness::CommandCode], 1);
    let day = world.lib().analysis(7, None, Some("2026-03-09")).unwrap();
    assert_eq!((day.usd, day.days.len()), (Some(1.75), 7));
    assert_eq!((day.harnesses.len(), day.harnesses[0].runs), (1, 1));
    assert!(day.failures.is_empty());
    assert_eq!(day.longest.len(), 1);
    assert!(world.lib().analysis(7, None, Some("2026-01-01")).is_err());
    let json = world.lib().query("analysis", json!({ "days": 7 })).unwrap();
    assert_eq!(json["days"][6]["byHarness"]["commandCode"], json!(null));
    assert_eq!(json["harnesses"][2]["harness"], "commandCode");
}

#[test]
fn the_system_knows_the_local_day_when_the_clock_does_not() {
    struct Real;
    impl lemnos_chat::Clock for Real {
        fn now(&self) -> i64 {
            NOW
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let library = ChatLibrary::open(
        World::config(dir.path()),
        std::sync::Arc::new(common::FakeRunner::default()),
        std::sync::Arc::new(common::FakeProfiles::default()),
        std::sync::Arc::new(Real),
        |_| {},
    )
    .unwrap();
    let days = library.analysis(7, None, None).unwrap().days;
    assert!(["2026-03-09", "2026-03-10", "2026-03-11"].contains(&days[6].day.as_str()));
}

#[test]
fn old_steps_are_trimmed_of_output_thinking_and_diffs() {
    let mut world = World::new();
    let chat = world.start("x");
    let run = world.runner.run(0);
    let mut full = step("1", StepKind::Run, StepState::Done, "Ran");
    full.command = Some("make".into());
    full.output = Some("lots".into());
    full.thinking = Some("hm".into());
    full.files = Some(files("a.txt"));
    run.emit(RunEvent::Step { step: full });
    run.emit(RunEvent::Step {
        step: step("2", StepKind::Read, StepState::Done, "Read"),
    });
    run.done();
    let before = world.lib().chat(&chat, None).unwrap();

    world.advance(100 * DAY);
    world.lib().tick().unwrap();
    assert!(!world.lib().chat(&chat, None).unwrap().steps[0].trimmed);
    world.lib().set_retention(Retention::Days365).unwrap();
    assert!(!world.lib().chat(&chat, None).unwrap().steps[0].trimmed);
    world.lib().set_retention(Retention::Days90).unwrap();
    let after = world.lib().chat(&chat, Some(before.rev)).unwrap();
    assert_eq!(after.steps.len(), 1);
    let kept = &after.steps[0];
    assert!(kept.trimmed);
    assert_eq!(kept.report.output, None);
    assert_eq!(kept.report.thinking, None);
    assert_eq!(kept.report.command.as_deref(), Some("make"));
    let file = &kept.report.files.as_ref().unwrap()[0];
    assert_eq!((file.path.as_str(), &file.diff), ("a.txt", &None));
    world.open();
    assert!(world.lib().chat(&chat, None).unwrap().steps[0].trimmed);
}

#[test]
fn delete_delete_all_and_export() {
    let world = World::new();
    let first = world.start("keep me");
    world.runner.run(0).emit(RunEvent::Session {
        id: "secret-session".into(),
    });
    let second = world.start("delete me");
    let gone = world.runner.run(1);
    let export = world.lib().act("export", json!({})).unwrap();
    assert_eq!(export["version"], 1);
    assert_eq!(export["chats"].as_array().unwrap().len(), 2);
    assert!(!export.to_string().contains("secret-session"));

    let rev = world.lib().chat(&first, None).unwrap().rev;
    world.lib().delete(&second).unwrap();
    assert!(gone.is_stopped());
    gone.text("late words");
    assert!(world.lib().chat(&second, None).is_err());
    assert_eq!(world.lib().list(false).unwrap().len(), 1);

    world.lib().delete_all().unwrap();
    assert!(world.runner.run(0).is_stopped());
    assert!(world.lib().list(false).unwrap().is_empty());
    let new = world.start("after");
    assert!(new != first && new != second);
    assert!(world.lib().chat(&new, None).unwrap().rev > rev);
    assert_eq!(world.state(&new), ChatState::Working);
}

#[test]
fn the_list_and_the_folders() {
    let world = World::new();
    let first = world.start("first");
    world.advance(1000);
    let other = world.dir.path().to_string_lossy().into_owned();
    let second = world
        .lib()
        .act("send", json!({ "text": "second", "folder": other }))
        .unwrap();
    let run = world.runner.run(1);
    run.emit(RunEvent::Model {
        model: "large".into(),
    });
    run.emit(RunEvent::Step {
        step: step("1", StepKind::Read, StepState::Working, "Reading"),
    });
    let list = world.lib().query("list", json!({})).unwrap();
    assert_eq!(list[0]["id"], second);
    assert_eq!(list[0]["step"], "Reading");
    assert_eq!(list[0]["model"], "large");
    assert_eq!(list[0]["latest"], "second");
    assert_eq!(list[0]["began"], NOW + 1000);
    assert_eq!(list[1]["harness"], "claude");

    world.lib().stop(&first).unwrap();
    world.lib().archive(&first, true).unwrap();
    assert_eq!(world.lib().list(false).unwrap().len(), 1);
    assert_eq!(world.lib().list(true).unwrap()[0].id, first);

    let folders = world.lib().folders().unwrap();
    assert!(folders[0].ends_with("Lemnos"));
    assert_eq!(folders[1..], [other]);
}

#[test]
fn an_unreadable_database_is_set_aside() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("data")).unwrap();
    std::fs::write(
        dir.path().join("data/chat.db"),
        "not a database".repeat(200),
    )
    .unwrap();
    let library = ChatLibrary::open(
        World::config(dir.path()),
        std::sync::Arc::new(common::FakeRunner::default()),
        std::sync::Arc::new(common::FakeProfiles::default()),
        std::sync::Arc::new(lemnos_chat::SystemClock),
        |_| {},
    )
    .unwrap();
    assert!(library.notice().unwrap().contains("chat.damaged-"));
}

#[test]
fn analysis_compares_two_accounts_of_one_harness_apart() {
    let world = World::new();
    a_run(&world, NOW, "amber", Some(0.5), false, 1000);
    a_run(&world, NOW, "aspen", Some(2.0), false, 3000);
    a_run(&world, NOW, "aspen", Some(4.0), false, 3000);
    let week = world.lib().analysis(7, None, None).unwrap();
    let apart: Vec<_> = week
        .harnesses
        .iter()
        .map(|h| (h.profile.as_str(), h.harness, h.runs, h.usd_per_run))
        .collect();
    assert_eq!(
        apart,
        [
            ("amber", Harness::Claude, 1, Some(0.5)),
            ("aspen", Harness::Claude, 2, Some(3.0)),
        ]
    );
}
