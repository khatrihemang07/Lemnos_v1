//! A long chat: what one answer carries, and how the rest is had.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;

use common::{World, step};
use lemnos_chat::{FileChange, RunEvent, StepKind, StepReport, StepState};
use serde_json::{Value, json};

fn big(key: usize) -> StepReport {
    let mut report = step(&format!("k{key}"), StepKind::Run, StepState::Done, "cmd");
    report.output = Some(format!(
        "first {key}{} last {key}",
        "x".repeat(32 * 1024 - 40)
    ));
    report
}

/// A chat with one run of `count` large steps.
fn long(world: &World, count: usize) -> String {
    let chat = world.start("first");
    for n in 0..count {
        world.runner.last().emit(RunEvent::Step { step: big(n) });
    }
    world.runner.last().done();
    chat
}

fn ids(view: &Value) -> Vec<String> {
    let steps = view["steps"].as_array().unwrap();
    steps
        .iter()
        .map(|s| s["id"].as_str().unwrap().into())
        .collect()
}

fn size(value: &Value) -> usize {
    serde_json::to_vec(value).unwrap().len()
}

#[test]
fn an_answer_holds_the_newest_steps_cut_short_and_older_ones_on_request() {
    let world = World::new();
    let chat = long(&world, 550);
    let ask = |name: &str, input| world.lib().query(name, input).unwrap();
    let run = world.lib().chat(&chat, None).unwrap().runs[0].id.clone();
    assert_eq!(world.lib().chat(&chat, None).unwrap().runs[0].steps, 550);

    for (name, id) in [("chat", &chat), ("run", &run)] {
        let mut view = ask(name, json!({ "id": id }));
        assert!(size(&view) < 4 << 20, "{name}: {}", size(&view));
        let last = view["steps"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(last["key"], "k549");
        assert_eq!(last["cut"], true);
        let output = last["output"].as_str().unwrap();
        assert!(output.len() < 5_000, "{}", output.len());
        assert!(output.starts_with("first 549") && output.ends_with("last 549"));

        let mut seen: BTreeSet<String> = ids(&view).into_iter().collect();
        while view["older"] == true {
            view = ask(name, json!({ "id": id, "before": ids(&view)[0] }));
            // Nothing to take the next `rev` from.
            assert_eq!(view["rev"], 0);
            assert!(size(&view) < 4 << 20);
            for step in ids(&view) {
                assert!(seen.insert(step), "told twice");
            }
        }
        assert_eq!(seen.len(), 550);

        let whole = ask("step", json!({ "id": last["id"] }));
        assert_eq!(whole["cut"], false);
        assert_eq!(whole["output"], big(549).output.unwrap());
    }
}

#[test]
fn asking_after_a_rev_pages_without_missing_a_step() {
    let world = World::new();
    let chat = long(&world, 550);
    let mut after = 0;
    let mut seen = BTreeSet::new();
    loop {
        let view = world.lib().chat(&chat, Some(after)).unwrap();
        assert!(view.rev > after);
        after = view.rev;
        seen.extend(view.steps.into_iter().map(|s| s.id));
        if !view.more {
            break;
        }
    }
    assert_eq!(seen.len(), 550);
    assert_eq!(after, world.lib().chat(&chat, None).unwrap().rev);
}

#[test]
fn what_is_stored_of_one_step_is_bounded() {
    let world = World::new();
    let chat = world.start("first");
    let mut huge = big(0);
    huge.output = Some("é".repeat(3 << 20));
    huge.thinking = Some("\u{1}".repeat(3 << 20));
    huge.command = Some("c".repeat(1 << 20));
    huge.files = Some(
        (0..2000)
            .map(|n| FileChange {
                path: format!("{n}-{}", "p".repeat(2000)),
                diff: Some("d".repeat(4096)),
                ..FileChange::default()
            })
            .collect(),
    );
    world.runner.last().emit(RunEvent::Step { step: huge });
    let view = world.lib().query("chat", json!({ "id": chat })).unwrap();
    assert!(size(&view) < 200 << 10, "{}", size(&view));
    let id = view["steps"][0]["id"].clone();
    let whole = world.lib().query("step", json!({ "id": id })).unwrap();
    assert!(size(&whole) < 2 << 20, "{}", size(&whole));
    let export = world.lib().export().unwrap();
    assert!(!export.chats[0].steps[0].cut);
}
