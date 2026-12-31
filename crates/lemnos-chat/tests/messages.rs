//! A chat of thousands of messages, and what its row says of steps at work.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;

use common::{World, step};
use lemnos_chat::{ActivityQuery, RunEvent, StepKind, StepState};
use serde_json::{Value, json};

fn ids(view: &Value, what: &str) -> Vec<String> {
    let all = view[what].as_array().unwrap();
    all.iter()
        .map(|m| m["id"].as_str().unwrap().into())
        .collect()
}

fn size(value: &Value) -> usize {
    serde_json::to_vec(value).unwrap().len()
}

#[test]
fn a_chat_row_counts_the_steps_at_work_and_names_the_first_begun() {
    let world = World::new();
    let chat = world.start("x");
    let run = world.runner.run(0);
    for (key, label) in [("1", "first"), ("2", "second"), ("3", "third")] {
        run.emit(RunEvent::Step {
            step: step(key, StepKind::Run, StepState::Working, label),
        });
        world.advance(10);
    }
    let row = world.lib().query("list", json!({})).unwrap()[0].clone();
    assert_eq!(
        (&row["stepsWorking"], &row["step"]),
        (&json!(3), &json!("first"))
    );
    run.emit(RunEvent::Step {
        step: step("1", StepKind::Run, StepState::Done, "first"),
    });
    let row = world.lib().chat(&chat, None).unwrap().chat;
    assert_eq!(
        (row.steps_working, row.step.as_deref()),
        (2, Some("second"))
    );
    run.done();
    assert_eq!(world.lib().chat(&chat, None).unwrap().chat.steps_working, 0);
}

#[test]
fn thousands_of_messages_arrive_newest_first_and_older_ones_on_request() {
    let world = World::new();
    let chat = world.start("message 0");
    for n in 0..1200 {
        let run = world.runner.last();
        run.emit(RunEvent::Answer {
            text: format!("answer {n} {}", "words ".repeat(400)),
        });
        run.done();
        world.advance(1000);
        world.say(&chat, &format!("message {} {}", n + 1, "more ".repeat(400)));
    }
    let ask = |input| world.lib().query("chat", input).unwrap();
    let mut view = ask(json!({ "id": chat }));
    assert!(size(&view) < 3 << 20, "{}", size(&view));
    assert_eq!(view["olderMessages"], true);
    assert_eq!(view["older"], false);
    let newest = view["messages"].as_array().unwrap().last().unwrap().clone();
    assert!(newest["text"].as_str().unwrap().starts_with("message 1200"));
    // Only the runs of what is here.
    assert!(view["runs"].as_array().unwrap().len() <= 101);

    let mut seen: BTreeSet<String> = ids(&view, "messages").into_iter().collect();
    while view["olderMessages"] == true {
        view = ask(json!({ "id": chat, "before": ids(&view, "messages")[0] }));
        assert_eq!(view["rev"], 0);
        assert!(view["steps"].as_array().unwrap().is_empty());
        assert!(size(&view) < 3 << 20);
        for id in ids(&view, "messages") {
            assert!(seen.insert(id), "told twice");
        }
    }
    assert_eq!(seen.len(), 2401);

    let mut after = 0;
    let mut paged = BTreeSet::new();
    loop {
        let view = ask(json!({ "id": chat, "after": after }));
        assert!(size(&view) < 3 << 20);
        after = view["rev"].as_i64().unwrap();
        paged.extend(ids(&view, "messages"));
        if view["more"] == false {
            break;
        }
    }
    assert_eq!(paged, seen);
}

#[test]
fn a_very_long_message_is_cut_and_can_be_had_whole() {
    let world = World::new();
    let chat = world.start("x");
    let long = format!("begins {} ends", "é".repeat(100_000));
    let run = world.runner.run(0);
    run.emit(RunEvent::Answer { text: long.clone() });
    run.done();
    let view = world.lib().query("chat", json!({ "id": chat })).unwrap();
    let message = &view["messages"][1];
    assert_eq!(message["cut"], true);
    let text = message["text"].as_str().unwrap();
    assert!(text.len() <= 16 * 1024 && text.starts_with("begins") && text.ends_with("ends"));
    assert_eq!(view["messages"][0]["cut"], false);
    let whole = world
        .lib()
        .query("message", json!({ "id": message["id"] }))
        .unwrap();
    assert_eq!(
        (&whole["text"], &whole["cut"]),
        (&json!(long), &json!(false))
    );
    assert_eq!(
        world.lib().export().unwrap().chats[0].messages[1].text,
        long
    );

    // What is kept of one is bounded too, and what is typed is never cut.
    world.say(&chat, "again");
    let run = world.runner.last();
    for _ in 0..3 {
        run.text(&"w".repeat(600_000));
        world.lib().tick().unwrap();
    }
    run.done();
    let last = world
        .lib()
        .chat(&chat, None)
        .unwrap()
        .messages
        .pop()
        .unwrap();
    let whole = world
        .lib()
        .query("message", json!({ "id": last.id }))
        .unwrap();
    assert!(whole["text"].as_str().unwrap().len() <= 1 << 20);
    let refused = json!({ "chat": chat, "text": "y".repeat((1 << 20) + 1) });
    assert!(world.lib().act("send", refused).is_err());
}

#[test]
fn search_finds_words_in_answers_and_steps_until_they_are_deleted() {
    let world = World::new();
    let chat = world.start("Look at the Harbour notes");
    let run = world.runner.run(0);
    let mut report = step("1", StepKind::Run, StepState::Done, "ran");
    report.output = Some("the quokka said \"hello\" 100% of the time".into());
    run.emit(RunEvent::Step { step: report });
    run.text("A pelican ");
    run.text("answered.");
    run.done();
    let count = |words: &str| {
        let query = ActivityQuery {
            search: Some(words.into()),
            ..ActivityQuery::default()
        };
        world.lib().activity(&query).unwrap().runs.len()
    };
    for words in [
        "QUOKKA",
        "said \"hello\"",
        "100%",
        "pelican answered",
        "harbour",
        "no",
    ] {
        assert_eq!(count(words), 1, "{words}");
    }
    assert_eq!(count("walrus"), 0);
    // Too short to be looked for in what steps printed.
    assert_eq!(count("qu"), 0);
    world.lib().delete(&chat).unwrap();
    for words in ["quokka", "pelican", "harbour"] {
        assert_eq!(count(words), 0, "{words}");
    }
}
