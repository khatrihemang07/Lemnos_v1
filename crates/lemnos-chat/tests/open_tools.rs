//! Tools that stay open: messages taken in mid-work, questions and their answers, closing.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;

use common::{World, message, until};
use lemnos_chat::{
    ChatState, Choice, Ending, MessageState, Outcome, ProcessId, Question, RunEvent, Send,
};
use serde_json::json;

fn hearing() -> (World, String) {
    let world = World::new();
    world.runner.hears.store(true, Ordering::SeqCst);
    let chat = world.start("Plan the invented garden");
    world
        .runner
        .run(0)
        .emit(RunEvent::Session { id: "s-1".into() });
    (world, chat)
}

fn question(text: &str, choices: &[&str]) -> Question {
    Question {
        question: text.into(),
        header: None,
        options: choices
            .iter()
            .map(|label| Choice {
                label: (*label).into(),
                description: None,
            })
            .collect(),
        multi: false,
    }
}

fn ask(world: &World, run: usize) {
    world.runner.run(run).emit(RunEvent::Asked {
        id: "q1".into(),
        questions: vec![
            question("Tea or coffee?", &["Tea", "Coffee"]),
            question("How many?", &[]),
        ],
    });
}

fn answers(chat: &str) -> serde_json::Value {
    json!({ "chat": chat, "id": "q1", "answers": [["Coffee"], ["about three"]] })
}

fn labels(world: &World, chat: &str) -> Vec<(String, String)> {
    let view = world.lib().chat(chat, None).unwrap();
    view.steps
        .iter()
        .map(|s| (s.report.key.clone(), s.report.label.clone()))
        .collect()
}

#[test]
fn a_message_taken_in_mid_work_belongs_to_that_run() {
    let (world, chat) = hearing();
    world.advance(1000);
    world.say(&chat, "Roses too");
    let run = world.runner.run(0);
    let (id, text) = run.said.lock().unwrap()[0].clone();
    assert_eq!(text, "Roses too");

    let view = world.lib().chat(&chat, None).unwrap();
    let said = view.messages.iter().find(|m| m.id == id).unwrap();
    assert_eq!(said.state, MessageState::Sent);
    assert_eq!(said.run.as_deref(), Some(view.runs[0].id.as_str()));
    assert!(said.at > view.runs[0].began);

    run.emit(RunEvent::Took { id: id.clone() });
    let view = world.lib().chat(&chat, None).unwrap();
    let said = view.messages.iter().find(|m| m.id == id).unwrap();
    assert_eq!(said.state, MessageState::Done);
    run.done();
    assert_eq!(world.runner.count(), 1);
    assert_eq!(world.state(&chat), ChatState::Idle);
}

#[test]
fn one_said_but_never_taken_goes_with_the_next_run() {
    let (world, chat) = hearing();
    world.say(&chat, "Roses too");
    world.runner.run(0).done();
    let next = world.runner.run(1);
    assert_eq!(next.request.prompt, "Roses too");
    assert_eq!(next.request.chat, chat);
}

#[test]
fn one_not_taken_waits_and_so_does_what_follows_it() {
    let world = World::new();
    let chat = world.start("Plan");
    world
        .runner
        .run(0)
        .emit(RunEvent::Session { id: "s-1".into() });
    world.say(&chat, "Roses too");
    let view = world.lib().chat(&chat, None).unwrap();
    let waiting = view.messages.last().unwrap();
    assert_eq!((waiting.state, &waiting.run), (MessageState::Sent, &None));

    // A skill never goes in mid-work, nor anything behind one that waits.
    let (world, chat) = hearing();
    world
        .lib()
        .send(Send {
            skill: Some("notes".into()),
            ..message(Some(&chat), "/notes now")
        })
        .unwrap();
    world.say(&chat, "and this");
    assert!(world.runner.run(0).said.lock().unwrap().is_empty());
    world
        .lib()
        .send(Send {
            model: Some("other".into()),
            ..message(Some(&chat), "with another model")
        })
        .unwrap();
    assert!(world.runner.run(0).said.lock().unwrap().is_empty());
}

#[test]
fn a_question_shows_on_the_chat_and_is_answered_once() {
    let (world, chat) = hearing();
    ask(&world, 0);
    let row = world.lib().chat(&chat, None).unwrap().chat;
    assert_eq!(row.state, ChatState::Working);
    let asks = row.asks.unwrap();
    assert_eq!((asks.id.as_str(), asks.questions.len()), ("q1", 2));
    assert!(labels(&world, &chat).is_empty());

    // Too few answers are not an answer.
    let short = json!({ "chat": chat, "id": "q1", "answers": [["Tea"]] });
    assert!(world.lib().act("answer", short).is_err());

    world.lib().act("answer", answers(&chat)).unwrap();
    let again = world.lib().act("answer", answers(&chat)).unwrap_err();
    assert_eq!(
        again.to_string(),
        "That question has already been answered."
    );
    let run = world.runner.run(0);
    run.emit(RunEvent::AskEnded { id: "q1".into() });
    assert_eq!(run.answered.lock().unwrap().len(), 1);
    assert!(world.lib().chat(&chat, None).unwrap().chat.asks.is_none());
    assert_eq!(
        labels(&world, &chat),
        [
            ("ask:q1:0".into(), "Tea or coffee? Coffee".into()),
            ("ask:q1:1".into(), "How many? about three".into()),
        ]
    );
}

#[test]
fn stopping_ends_the_question_unanswered() {
    let (world, chat) = hearing();
    ask(&world, 0);
    world.lib().stop(&chat).unwrap();
    assert!(world.runner.run(0).is_stopped());
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Stopped);
    assert!(view.chat.asks.is_none());
    assert_eq!(labels(&world, &chat)[0].1, "Tea or coffee? Not answered");
    let gone = world.lib().act("answer", answers(&chat)).unwrap_err();
    assert_eq!(gone.to_string(), "That question is no longer open.");
}

#[test]
fn a_crash_ends_the_question_and_idle_tools_are_ended() {
    let (mut world, chat) = hearing();
    ask(&world, 0);
    let tool = vec![ProcessId {
        pid: 4_000_000,
        began: "then".into(),
    }];
    *world.runner.tools.lock().unwrap() = vec![tool.clone()];
    world.runner.keeps(&[&chat]);
    // Gone without a word: the library is not dropped.
    std::mem::forget(world.library.take());
    world.open();
    assert!(
        world
            .runner
            .ended
            .lock()
            .unwrap()
            .iter()
            .any(|(p, _)| *p == tool)
    );
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Interrupted);
    assert!(view.chat.asks.is_none() && !view.chat.open);
    assert_eq!(labels(&world, &chat)[0].1, "Tea or coffee? Not answered");
    world.lib().carry_on(&chat).unwrap();
    assert_eq!(world.runner.count(), 1);
}

#[test]
fn open_tools_are_shown_closed_and_do_not_count_in_the_queue() {
    let world = World::new();
    let chats: Vec<_> = ["a", "b", "c"].iter().map(|t| world.start(t)).collect();
    for n in 0..3 {
        world.runner.run(n).done();
    }
    let all: Vec<&str> = chats.iter().map(String::as_str).collect();
    world.runner.keeps(&all);
    let fourth = world.start("d");
    assert_eq!(world.state(&fourth), ChatState::Working);
    assert!(world.lib().chat(&chats[0], None).unwrap().chat.open);

    let busy = world.lib().act("close", json!({ "chat": fourth }));
    assert!(busy.is_err());
    world
        .lib()
        .act("close", json!({ "chat": chats[0] }))
        .unwrap();
    assert!(!world.lib().chat(&chats[0], None).unwrap().chat.open);

    world.lib().archive(&chats[1], true).unwrap();
    world.lib().give_to(&chats[2], "birch", None).unwrap();
    world.lib().delete(&chats[0]).unwrap();
    assert_eq!(
        *world.runner.closed.lock().unwrap(),
        [
            chats[0].clone(),
            chats[1].clone(),
            chats[2].clone(),
            chats[0].clone()
        ]
    );
}

#[test]
fn commands_left_running_are_counted_at_rest_and_end_with_the_tool() {
    let world = World::new();
    let chat = world.start("Water the invented garden");
    let running = |world: &World| world.lib().chat(&chat, None).unwrap().chat.running;
    *world.runner.running.lock().unwrap() = vec![(chat.clone(), 2)];
    world.runner.keeps(&[&chat]);
    assert_eq!(running(&world), 0, "its steps say so while it works");
    world.lib().stop(&chat).unwrap();
    assert_eq!(world.state(&chat), ChatState::Stopped);
    assert_eq!(running(&world), 2);

    // One ends by itself: the chat is told of.
    world.changes.lock().unwrap().clear();
    *world.runner.running.lock().unwrap() = vec![(chat.clone(), 1)];
    world.runner.keeps(&[&chat]);
    until("the change", || !world.changes.lock().unwrap().is_empty());
    assert_eq!(running(&world), 1);

    world.lib().act("close", json!({ "chat": chat })).unwrap();
    assert_eq!(running(&world), 0);
    assert_eq!(world.state(&chat), ChatState::Stopped);
}

#[test]
fn quitting_closes_every_tool() {
    let world = World::new();
    let chat = world.start("a");
    world.runner.run(0).done();
    world.runner.keeps(&[&chat]);
    world.lib().shutdown(std::time::Duration::from_secs(1));
    assert_eq!(*world.runner.closed.lock().unwrap(), [chat]);
}

#[test]
fn a_waiting_question_is_listed_for_notices() {
    let (world, chat) = hearing();
    ask(&world, 0);
    let ended = world.lib().query("ended", json!({})).unwrap();
    assert_eq!(ended["asking"][0]["chat"], json!(chat));
    assert!(ended["asking"][0]["id"].as_str().unwrap().ends_with(":q1"));
    world.runner.run(0).done();
    let ended = world.lib().query("ended", json!({})).unwrap();
    assert_eq!(ended["asking"], json!([]));
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.runs[0].outcome, Outcome::Done);
    assert_eq!(labels(&world, &chat)[1].1, "How many? Not answered");
}

#[test]
fn an_older_database_opens_and_takes_a_question() {
    let mut world = World::new();
    world.library = None;
    let data = world.dir.path().join("data");
    std::fs::remove_dir_all(&data).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    rusqlite::Connection::open(data.join("chat.db"))
        .unwrap()
        .execute_batch(include_str!("fixtures/chat_v010_used.sql"))
        .unwrap();
    world.open();
    assert!(world.lib().notice().is_none());
    let chat = world.start("Plan the invented garden");
    ask(&world, world.runner.count() - 1);
    assert!(world.lib().chat(&chat, None).unwrap().chat.asks.is_some());
}

fn tool(pid: i32) -> Vec<ProcessId> {
    vec![ProcessId {
        pid,
        began: "then".into(),
    }]
}

fn ended(world: &World) -> Vec<Vec<ProcessId>> {
    let ended = world.runner.ended.lock().unwrap();
    ended
        .iter()
        .map(|(processes, _)| processes.clone())
        .collect()
}

#[test]
fn a_quit_that_cannot_wait_leaves_the_tools_to_be_ended_at_the_next_start() {
    let mut world = World::new();
    let chat = world.start("a");
    world.runner.run(0).done();
    *world.runner.tools.lock().unwrap() = vec![tool(4_000_001)];
    world.runner.keeps(&[&chat]);
    world.runner.slow_close.store(true, Ordering::SeqCst);
    world.lib().shutdown(std::time::Duration::from_millis(20));
    world.open();
    assert_eq!(ended(&world), [tool(4_000_001)]);
}

#[test]
fn two_notices_at_once_store_the_newer_list_last() {
    let mut world = World::new();
    let (release, held) = std::sync::mpsc::channel();
    *world.runner.tools.lock().unwrap() = vec![tool(4_000_001)];
    *world.runner.hold_read.lock().unwrap() = Some(held);
    let runner = world.runner.clone();
    let first = std::thread::spawn(move || runner.keeps(&[]));
    until("the first reading", || {
        world.runner.hold_read.lock().unwrap().is_none()
    });
    *world.runner.tools.lock().unwrap() = vec![tool(4_000_002)];
    let runner = world.runner.clone();
    let second = std::thread::spawn(move || runner.keeps(&[]));
    std::thread::sleep(std::time::Duration::from_millis(200));
    release.send(()).unwrap();
    first.join().unwrap();
    second.join().unwrap();
    std::mem::forget(world.library.take());
    world.open();
    assert_eq!(ended(&world), [tool(4_000_002)]);
}

#[test]
fn a_chat_at_work_or_asking_is_not_archived() {
    let (world, chat) = hearing();
    ask(&world, 0);
    let refused = world.lib().archive(&chat, true).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Still working. Stop it first, or wait."
    );
    assert!(!world.lib().chat(&chat, None).unwrap().chat.archived);
    world.lib().stop(&chat).unwrap();
    world.lib().archive(&chat, true).unwrap();
}

#[test]
fn words_after_a_message_was_taken_go_below_it() {
    let (world, chat) = hearing();
    let run = world.runner.run(0);
    run.text("Looking");
    world.lib().tick().unwrap();
    world.say(&chat, "Roses too");
    let id = run.said.lock().unwrap()[0].0.clone();
    run.emit(RunEvent::Took { id });
    run.text(" and roses");
    world.lib().tick().unwrap();
    let texts = |world: &World| -> Vec<String> {
        let view = world.lib().chat(&chat, None).unwrap();
        view.messages.iter().map(|m| m.text.clone()).collect()
    };
    assert_eq!(texts(&world)[1..], ["Looking", "Roses too", " and roses"]);
    // The finished message holds both parts: the first is not said again.
    run.emit(RunEvent::Answer {
        text: "Looking and roses".into(),
    });
    assert_eq!(texts(&world)[1..], ["Looking", "Roses too", "and roses"]);
}

#[test]
fn a_turn_the_tool_begins_by_itself_is_a_run_without_a_message() {
    let (world, chat) = hearing();
    assert!(
        world.runner.wake(&chat, "A background job ended").is_none(),
        "while one is at work"
    );
    world.runner.run(0).done();
    world.lib().read(&chat, true).unwrap();
    world.advance(5000);
    let run = world
        .runner
        .wake(&chat, "A background job ended: Sleep")
        .unwrap();
    let row = &world.lib().list(false).unwrap()[0];
    assert_eq!(row.state, ChatState::Working);
    run.text("It is ready.");
    run.done();
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Idle);
    assert!(view.chat.unread);
    let own = view.runs.last().unwrap();
    assert_eq!(own.why.as_deref(), Some("A background job ended: Sleep"));
    assert_eq!(own.outcome, Outcome::Done);
    assert_eq!(view.messages.last().unwrap().run.as_ref(), Some(&own.id));
    assert_eq!(view.messages.len(), 2);
}

#[test]
fn a_turn_of_its_own_stops_asks_and_takes_or_holds_a_message() {
    let (world, chat) = hearing();
    world.runner.run(0).done();
    let run = world.runner.wake(&chat, "A background job ended").unwrap();
    run.text("Looking.");
    ask(&world, 0);
    run.emit(RunEvent::Asked {
        id: "q2".into(),
        questions: vec![question("Go on?", &["Yes"])],
    });
    assert!(world.lib().list(false).unwrap()[0].asks.is_some());
    world.say(&chat, "Meanwhile");
    let (id, _) = run.said.lock().unwrap()[0].clone();
    assert_eq!(world.runner.count(), 1, "no second run beside it");
    run.emit(RunEvent::Took { id });
    world.lib().stop(&chat).unwrap();
    assert!(run.is_stopped());
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.runs.last().unwrap().outcome, Outcome::Stopped);

    // One that takes no messages: it waits, and goes after.
    world.runner.hears.store(false, Ordering::SeqCst);
    let run = world.runner.wake(&chat, "A background job ended").unwrap();
    run.text("Looking.");
    world.say(&chat, "Later");
    assert_eq!(world.runner.count(), 1);
    run.done();
    until("the next run", || world.runner.count() == 2);
    assert!(world.runner.last().request.prompt.ends_with("Later"));
}

#[test]
fn a_turn_of_its_own_leaves_a_wait_for_the_limit_as_it_was() {
    let reset = common::NOW + 60_000;
    let (world, chat) = hearing();
    let run = world.runner.run(0);
    run.emit(RunEvent::Limit {
        resets_at: Some(reset),
    });
    run.end(Ending::Failed);
    world.lib().wait(&chat).unwrap();
    let row = |world: &World| world.lib().chat(&chat, None).unwrap().chat;

    let own = world.runner.wake(&chat, "A background job ended").unwrap();
    let working = row(&world);
    assert_eq!(
        (working.state, working.resets_at),
        (ChatState::Working, None)
    );
    own.text("It is ready.");
    own.done();
    let after = row(&world);
    assert_eq!(after.state, ChatState::Waiting);
    assert_eq!(after.resets_at, Some(reset));
    assert_eq!(after.reason.as_deref(), Some("Amber reached its limit."));

    // At the limit again, with a later reset: still waiting, for that one.
    let own = world.runner.wake(&chat, "A background job ended").unwrap();
    own.emit(RunEvent::Limit {
        resets_at: Some(reset + 1000),
    });
    own.end(Ending::Failed);
    let after = row(&world);
    assert_eq!(after.state, ChatState::Waiting);
    assert_eq!(after.resets_at, Some(reset + 1000));

    world.advance(120_000);
    world.lib().tick().unwrap();
    assert_eq!(row(&world).state, ChatState::Working);
    assert_eq!(world.runner.count(), 2);

    // Stopped by the user, it waits no more.
    let run = world.runner.run(1);
    run.emit(RunEvent::Limit {
        resets_at: Some(reset + 900_000),
    });
    run.end(Ending::Failed);
    world.lib().wait(&chat).unwrap();
    let own = world.runner.wake(&chat, "A background job ended").unwrap();
    world.lib().stop(&chat).unwrap();
    own.end(Ending::Stopped);
    assert_eq!(row(&world).state, ChatState::Stopped);
}

#[test]
fn a_message_held_over_a_limit_goes_alone_after_a_turn_of_its_own() {
    let world = World::new();
    let chat = world.start("Water the invented garden");
    let run = world.runner.run(0);
    run.emit(RunEvent::Limit {
        resets_at: Some(common::NOW + 1000),
    });
    // The tool never took it up.
    run.end(Ending::Failed);
    world.lib().wait(&chat).unwrap();
    world
        .runner
        .wake(&chat, "A background job ended")
        .unwrap()
        .done();
    world.advance(2000);
    world.lib().tick().unwrap();
    let prompt = world.runner.run(1).request.prompt.clone();
    assert!(prompt.ends_with("Water the invented garden"), "{prompt}");
}
