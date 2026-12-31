//! The queue, stopping, limits, recovery and hand-over.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::atomic::Ordering;

use common::{NOW, World, message, step};
use lemnos_chat::{
    ChatState, Ending, Harness, MessageState, Outcome, RunEvent, Send, Sender, StepKind, StepState,
};
use serde_json::json;

#[test]
fn four_chats_and_the_fourth_waits() {
    let world = World::new();
    let chats: Vec<_> = ["one", "two", "three", "four", "five"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    assert_eq!(world.runner.count(), 3);
    for chat in &chats[..3] {
        assert_eq!(world.state(chat), ChatState::Working);
    }
    let fourth = world.lib().chat(&chats[3], None).unwrap().chat;
    assert_eq!(
        (fourth.state, fourth.queue_place),
        (ChatState::Queued, Some(1))
    );
    assert_eq!(
        world.lib().chat(&chats[4], None).unwrap().chat.queue_place,
        Some(2)
    );

    world.runner.run(1).done();
    assert_eq!(world.runner.count(), 4);
    assert_eq!(world.runner.run(3).request.prompt, "four");
    assert_eq!(world.state(&chats[3]), ChatState::Working);
    assert_eq!(world.state(&chats[4]), ChatState::Queued);

    world.lib().set_max_runs(4).unwrap();
    assert_eq!(world.runner.count(), 5);
}

#[test]
fn a_message_while_working_runs_after_that_run_and_resumes_its_session() {
    let world = World::new();
    let chat = world.start("Sort the recipes");
    let first = world.runner.run(0);
    assert_eq!(first.request.session, None);
    assert!(first.request.folder.ends_with("Lemnos"));
    first.emit(RunEvent::Session { id: "s-1".into() });
    world.say(&chat, "By meal, please");
    world.say(&chat, "And desserts apart");
    assert_eq!(world.runner.count(), 1);
    assert_eq!(world.state(&chat), ChatState::Working);

    first.text("Done.");
    first.done();
    let second = world.runner.run(1);
    assert_eq!(second.request.session.as_deref(), Some("s-1"));
    assert_eq!(
        second.request.prompt,
        "By meal, please\n\nAnd desserts apart"
    );
    second.done();
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Idle);
    assert!(view.chat.unread);
    assert_eq!(view.runs.len(), 2);
    assert!(view.messages.iter().all(|m| m.state == MessageState::Done));
    world.lib().read(&chat, true).unwrap();
    assert!(!world.lib().chat(&chat, None).unwrap().chat.unread);
}

#[test]
fn the_first_message_makes_the_title() {
    let world = World::new();
    let chat = world.start("Some invoices are one cent too high since yesterday.\nFind out why.");
    let title = world.lib().chat(&chat, None).unwrap().chat.title;
    assert_eq!(
        title,
        "Some invoices are one cent too high since yesterday. Find out why."
    );
    let long = world.start(&"word ".repeat(40));
    let long = world.lib().chat(&long, None).unwrap().chat.title;
    assert!(long.chars().count() <= 80 && long.ends_with('…'));
    world.say(&chat, "More");
    world.lib().rename(&chat, "Invoices").unwrap();
    assert_eq!(
        world.lib().chat(&chat, None).unwrap().chat.title,
        "Invoices"
    );
}

#[test]
fn stop_while_queued_never_runs_it() {
    let world = World::new();
    let chats: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    world.lib().stop(&chats[3]).unwrap();
    assert_eq!(world.state(&chats[3]), ChatState::Stopped);
    world.runner.run(0).done();
    assert_eq!(world.runner.count(), 3);
    assert!(!world.lib().chat(&chats[3], None).unwrap().chat.unread);
}

#[test]
fn stop_while_working_ends_the_run_and_holds_what_was_queued_behind_it() {
    let world = World::new();
    let chat = world.start("Long work");
    let run = world.runner.run(0);
    run.emit(RunEvent::Step {
        step: step("1", StepKind::Run, StepState::Working, "Running tests"),
    });
    world.say(&chat, "and this too");
    world.lib().stop(&chat).unwrap();
    assert!(run.is_stopped());
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Stopped);
    assert!(!view.chat.unread);
    assert_eq!(view.runs[0].outcome, Outcome::Stopped);
    assert_eq!(view.steps[0].report.state, StepState::Failed);
    assert_eq!(world.runner.count(), 1);

    world.lib().tick().unwrap();
    assert_eq!(world.runner.count(), 1);
    world.say(&chat, "now go");
    let prompt = world.runner.last().request.prompt.clone();
    let (held, new) = (prompt.find("and this too"), prompt.find("now go"));
    assert!(held.is_some() && held < new, "{prompt}");
}

#[test]
fn a_chat_stopped_before_it_ran_keeps_its_message_over_a_restart() {
    let mut world = World::new();
    let chats: Vec<_> = ["a", "b", "c", "sort the photos"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    world.lib().stop(&chats[3]).unwrap();
    world.open();
    assert_eq!(world.state(&chats[3]), ChatState::Stopped);
    assert_eq!(world.runner.count(), 0);
    world.lib().carry_on(&chats[3]).unwrap();
    assert_eq!(world.runner.run(0).request.prompt, "sort the photos");
    let view = world.lib().chat(&chats[3], None).unwrap();
    assert_eq!(view.messages.len(), 1);
}

#[test]
fn a_key_is_never_in_debug_output() {
    let access = lemnos_chat::ProfileAccess {
        harness: Harness::Address,
        home: None,
        token_file: None,
        url: None,
        key: Some("invented-key".into()),
    };
    assert!(!format!("{access:?}").contains("invented-key"));
}

#[test]
fn a_stopped_run_holds_its_place_until_it_has_ended() {
    let world = World::new();
    world
        .runner
        .hold_stop
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let chat = world.start("a");
    world.lib().stop(&chat).unwrap();
    world.say(&chat, "again");
    assert_eq!(world.runner.count(), 1);
    world.runner.run(0).end(Ending::Failed);
    assert_eq!(world.runner.count(), 2);
    assert!(world.runner.run(1).request.prompt.ends_with("again"));
    let runs = world.lib().chat(&chat, None).unwrap().runs;
    assert_eq!(runs[0].outcome, Outcome::Stopped);
}

#[test]
fn stop_all_stops_working_and_queued() {
    let world = World::new();
    let chats: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    world.lib().act("stopAll", json!({})).unwrap();
    assert_eq!(world.runner.count(), 3);
    for chat in &chats {
        assert_eq!(world.state(chat), ChatState::Stopped);
    }
}

#[test]
fn a_run_open_at_a_quit_reads_as_interrupted_and_queued_chats_still_run() {
    let mut world = World::new();
    let chats: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    let first = world.runner.run(0);
    first.emit(RunEvent::Session { id: "s-a".into() });
    first.text("Half an ans");
    first.emit(RunEvent::Step {
        step: step("1", StepKind::Read, StepState::Working, "Reading"),
    });
    world.open();

    assert!(first.is_stopped());
    let view = world.lib().chat(&chats[0], None).unwrap();
    assert_eq!(view.chat.state, ChatState::Interrupted);
    assert!(view.chat.unread);
    assert_eq!(view.runs[0].outcome, Outcome::Interrupted);
    assert_eq!(view.messages[1].text, "Half an ans");
    assert_eq!(view.messages[1].state, MessageState::Done);
    assert_eq!(view.steps[0].report.state, StepState::Failed);
    assert_eq!(world.runner.count(), 1);
    assert_eq!(world.runner.run(0).request.prompt, "d");

    world.lib().carry_on(&chats[0]).unwrap();
    let again = world.runner.last();
    assert_eq!(again.request.session.as_deref(), Some("s-a"));
    assert_eq!(again.request.prompt, "Carry on from where it stopped.");
}

#[test]
fn at_a_limit_it_waits_over_a_restart_and_runs_late() {
    let mut world = World::new();
    let chat = world.start("Big job");
    let run = world.runner.run(0);
    run.emit(RunEvent::Session { id: "s-1".into() });
    assert!(world.lib().wait(&chat).is_err());
    run.emit(RunEvent::Limit {
        resets_at: Some(NOW + 1000),
    });
    run.end(Ending::Failed);
    let row = world.lib().chat(&chat, None).unwrap().chat;
    assert_eq!(row.state, ChatState::Limited);
    assert_eq!(row.resets_at, Some(NOW + 1000));
    assert_eq!(row.reason.as_deref(), Some("Amber reached its limit."));

    world.lib().wait(&chat).unwrap();
    assert_eq!(world.state(&chat), ChatState::Waiting);
    world.lib().cancel_wait(&chat).unwrap();
    assert_eq!(world.state(&chat), ChatState::Limited);
    world.advance(2000);
    world.lib().tick().unwrap();
    assert_eq!(world.runner.count(), 1);

    world
        .clock
        .now
        .store(NOW, std::sync::atomic::Ordering::SeqCst);
    world.lib().wait(&chat).unwrap();
    world.open();
    assert_eq!(world.state(&chat), ChatState::Waiting);
    assert_eq!(world.runner.count(), 0);
    world.open();
    world.advance(10 * common::DAY);
    world.lib().tick().unwrap();
    assert_eq!(world.state(&chat), ChatState::Working);
    assert_eq!(world.runner.run(0).request.session.as_deref(), Some("s-1"));
}

#[test]
fn a_limit_without_a_time_cannot_be_waited_for() {
    let world = World::new();
    let chat = world.start("x");
    let run = world.runner.run(0);
    run.emit(RunEvent::Limit { resets_at: None });
    run.end(Ending::Failed);
    assert!(world.lib().wait(&chat).is_err());
    assert_eq!(world.state(&chat), ChatState::Limited);
}

#[test]
fn another_profile_gets_the_work_so_far_as_text_and_no_session() {
    let world = World::new();
    let chat = world.start("Make a page from books.csv");
    let run = world.runner.run(0);
    run.emit(RunEvent::Session {
        id: "secret-session".into(),
    });
    run.emit(RunEvent::Answer {
        text: "I read the list.".into(),
    });
    let mut wrote = step("1", StepKind::Run, StepState::Done, "Counted the books");
    wrote.command = Some("wc -l books.csv".into());
    wrote.output = Some("41 books.csv".into());
    run.emit(RunEvent::Step { step: wrote });
    assert!(world.lib().give_to(&chat, "birch", None).is_err());
    run.emit(RunEvent::Limit { resets_at: None });
    run.end(Ending::Failed);

    world.lib().give_to(&chat, "birch", Some("fast")).unwrap();
    let next = world.runner.run(1);
    assert_eq!(next.request.session, None);
    assert_eq!(next.request.profile.harness, Harness::Codex);
    assert_eq!(next.request.model.as_deref(), Some("fast"));
    let prompt = &next.request.prompt;
    for part in [
        "User: Make a page from books.csv",
        "AI: I read the list.",
        "Step (done): Counted the books",
        "command: wc -l books.csv",
        "Carry on from where it stopped.",
    ] {
        assert!(prompt.contains(part), "{part} not in {prompt}");
    }
    assert!(!prompt.contains("secret-session"));
    next.emit(RunEvent::Session { id: "s-b".into() });
    next.done();
    assert_eq!(
        world.lib().chat(&chat, None).unwrap().chat.harness,
        Harness::Codex
    );

    // Back again is another hand-over, with a new session.
    world
        .lib()
        .send(Send {
            profile: Some("amber".into()),
            ..message(Some(&chat), "Newest first")
        })
        .unwrap();
    assert_eq!(world.runner.run(2).request.session, None);
    assert!(world.runner.run(2).request.prompt.ends_with("Newest first"));
}

#[test]
fn a_hand_over_is_bounded_and_keeps_the_newest() {
    let world = World::new();
    let chat = world.start("start");
    for n in 0..20 {
        let run = world.runner.last();
        run.emit(RunEvent::Answer {
            text: format!("part {n:02} {}", "x".repeat(3000)),
        });
        run.done();
        if n < 19 {
            world.say(&chat, "more");
        }
    }
    world.lib().give_to(&chat, "cedar", None).unwrap();
    assert_eq!(world.runner.count(), 20);
    world.say(&chat, "continue");
    let prompt = &world.runner.last().request.prompt;
    assert!(prompt.len() < 26_000, "{}", prompt.len());
    assert!(prompt.contains("part 19") && !prompt.contains("part 00"));
    assert!(prompt.contains("Earlier parts are left out"));
}

#[test]
fn words_are_stored_grouped_and_an_answer_replaces_them() {
    let world = World::new();
    let chat = world.start("x");
    let run = world.runner.run(0);
    for _ in 0..500 {
        run.text("a ");
    }
    let during = world.lib().chat(&chat, None).unwrap();
    assert!(during.rev < 20, "stored per token: rev {}", during.rev);
    world.lib().tick().unwrap();
    let held = world.lib().chat(&chat, None).unwrap();
    assert_eq!(held.messages[1].text.len(), 1000);
    assert_eq!(held.messages[1].state, MessageState::Writing);
    run.emit(RunEvent::Answer {
        text: "Short.".into(),
    });
    run.text("Then ");
    run.text("more.");
    run.done();
    let texts: Vec<_> = world
        .lib()
        .chat(&chat, None)
        .unwrap()
        .messages
        .into_iter()
        .filter(|m| m.from == Sender::Ai)
        .map(|m| m.text)
        .collect();
    assert_eq!(texts, ["Short.", "Then more."]);
}

#[test]
fn what_is_refused() {
    let world = World::new();
    let chat = world.start("x");
    let refuse = |name: &str, input| assert!(world.lib().act(name, input).is_err(), "{name}");
    refuse(
        "send",
        json!({ "chat": chat, "text": "y", "folder": "/tmp" }),
    );
    refuse("send", json!({ "text": "  " }));
    refuse("send", json!({ "text": "y", "profile": "nobody" }));
    refuse("send", json!({ "text": "y", "folder": "/no/such/folder" }));
    refuse("send", json!({ "chat": "c999", "text": "y" }));
    refuse(
        "send",
        json!({ "chat": chat, "text": "y", "profile": "birch" }),
    );
    refuse("carryOn", json!({ "chat": chat }));
    refuse("wait", json!({ "chat": chat }));
    refuse("pin", json!({ "chat": "c999", "on": true }));
    refuse("nothing", json!({}));
    assert_eq!(world.lib().chat(&chat, None).unwrap().messages.len(), 1);
}

/// A run that ended by itself leaves what it started, such as a dev server, until the chat is
/// stopped or deleted, or Lemnos quits.
#[test]
fn what_a_finished_run_left_is_ended_only_by_stop_delete_and_quit() {
    let mut world = World::new();
    world.runner.leaves.store(true, Ordering::SeqCst);
    let chats: Vec<_> = ["one", "two", "three"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    let runs: Vec<_> = (0..3).map(|n| world.runner.run(n)).collect();
    for run in &runs {
        run.done();
    }
    world.say(&chats[0], "and more");
    world.runner.last().done();
    assert!(runs.iter().all(|run| !run.is_stopped()));

    world.lib().stop(&chats[0]).unwrap();
    assert!(runs[0].is_stopped() && !runs[1].is_stopped());
    world.lib().delete(&chats[1]).unwrap();
    assert!(runs[1].is_stopped() && !runs[2].is_stopped());
    world.open();
    assert!(runs[2].is_stopped());
}
