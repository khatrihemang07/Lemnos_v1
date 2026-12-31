//! What the review before v0.1.0 found.
#![allow(clippy::unwrap_used)]

mod common;

use common::World;
use lemnos_chat::{ChatState, Ending, MessageState, ProcessId, RunEvent};

fn unstarted(world: &World) {
    world.runner.last().emit(RunEvent::Ended {
        outcome: Ending::Failed,
        reason: Some("The token file is missing.".into()),
    });
}

fn session(world: &World, id: &str) {
    world
        .runner
        .last()
        .emit(RunEvent::Session { id: id.into() });
}

#[test]
fn a_message_whose_run_never_reached_the_tool_goes_with_the_next_one() {
    let world = World::new();
    let chat = world.start("first");
    session(&world, "s1");
    world.runner.last().done();
    world.say(&chat, "delete the old logs");
    unstarted(&world);
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Failed);
    let waiting = view.messages.last().unwrap();
    assert_eq!((waiting.state, &waiting.run), (MessageState::Sent, &None));

    world.lib().carry_on(&chat).unwrap();
    let again = world.runner.last();
    assert_eq!(again.request.prompt, "delete the old logs");
    assert_eq!(again.request.session.as_deref(), Some("s1"));
    unstarted(&world);
    world.say(&chat, "and the caches");
    assert_eq!(
        world.runner.last().request.prompt,
        "delete the old logs\n\nand the caches"
    );
    session(&world, "s1");
    let view = world.lib().chat(&chat, None).unwrap();
    let run = view.runs.last().unwrap().id.clone();
    for message in &view.messages[view.messages.len() - 2..] {
        assert_eq!(message.state, MessageState::Done);
        assert_eq!(message.run.as_deref(), Some(run.as_str()));
    }
    world.runner.last().done();
    world.say(&chat, "thanks");
    assert_eq!(world.runner.last().request.prompt, "thanks");
}

#[test]
fn a_message_stays_waiting_over_a_quit_before_the_tool_started() {
    let mut world = World::new();
    let chat = world.start("first");
    world.open();
    assert_eq!(world.state(&chat), ChatState::Interrupted);
    world.lib().carry_on(&chat).unwrap();
    assert_eq!(world.runner.last().request.prompt, "first");
}

#[test]
fn give_to_runs_the_held_messages_of_a_stopped_or_interrupted_chat() {
    for profile in ["amber", "birch"] {
        let mut world = World::new();
        let chat = world.start("first");
        session(&world, "s1");
        world.say(&chat, "queued one");
        world.lib().stop(&chat).unwrap();
        world.lib().give_to(&chat, profile, None).unwrap();
        assert_eq!(world.runner.count(), 2, "{profile}");
        assert!(world.runner.last().request.prompt.ends_with("queued one"));

        session(&world, "s2");
        world.say(&chat, "queued two");
        world.open();
        assert_eq!(world.state(&chat), ChatState::Interrupted);
        world.lib().give_to(&chat, profile, None).unwrap();
        assert!(world.runner.last().request.prompt.ends_with("queued two"));
    }
}

#[test]
fn a_chat_that_finished_as_it_was_stopped_can_still_run_what_it_held() {
    let world = World::new();
    world
        .runner
        .hold_stop
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let chat = world.start("first");
    session(&world, "s1");
    world.say(&chat, "queued one");
    world.lib().stop(&chat).unwrap();
    world.runner.last().done();
    assert_eq!(world.state(&chat), ChatState::Idle);
    world.lib().carry_on(&chat).unwrap();
    assert!(world.runner.last().request.prompt.contains("queued one"));
}

#[test]
fn a_session_is_dropped_when_the_account_folder_is_no_longer_its_own() {
    let world = World::new();
    let chat = world.start("first");
    session(&world, "s1");
    world.runner.last().done();
    *world.home.lock().unwrap() = Some("~/other-account".into());
    world.say(&chat, "second");
    let run = world.runner.last();
    assert_eq!(run.request.session, None);
    assert!(run.request.prompt.contains("User: first"));
    session(&world, "s2");
    run.done();
    world.say(&chat, "third");
    assert_eq!(world.runner.last().request.session.as_deref(), Some("s2"));
}

fn gone(world: &World) {
    let run = world.runner.last();
    run.emit(RunEvent::SessionMissing);
    run.emit(RunEvent::Ended {
        outcome: Ending::Failed,
        reason: Some("No conversation found.".into()),
    });
}

#[test]
fn a_session_the_harness_no_longer_has_is_started_again_once_as_text() {
    let world = World::new();
    let chat = world.start("first");
    session(&world, "s1");
    world.runner.last().done();
    world.say(&chat, "second");
    gone(&world);
    assert_eq!(world.runner.count(), 3);
    let again = world.runner.last();
    assert_eq!(again.request.session, None);
    assert!(again.request.prompt.contains("User: first"));
    assert!(again.request.prompt.ends_with("second"));
    assert_eq!(world.state(&chat), ChatState::Working);
    // Nothing more can be missing from a run without a session.
    gone(&world);
    assert_eq!(world.runner.count(), 3);
    let view = world.lib().chat(&chat, None).unwrap();
    assert_eq!(view.chat.state, ChatState::Failed);
    assert_eq!(view.runs.len(), 2);
    assert_eq!(view.messages.last().unwrap().state, MessageState::Sent);
    world.say(&chat, "third");
    assert_eq!(world.runner.last().request.session, None);
}

#[test]
fn what_a_crash_left_running_is_ended_before_anything_runs() {
    let mut world = World::new();
    let processes = vec![ProcessId {
        pid: 4242,
        began: "Tue Mar 10 12:00:00 2026".into(),
    }];
    let chats: Vec<_> = ["a", "b", "c", "d"]
        .iter()
        .map(|t| world.start(t))
        .collect();
    world.runner.run(0).emit(RunEvent::Processes {
        processes: processes.clone(),
    });
    let done = world.runner.run(1);
    done.emit(RunEvent::Processes {
        processes: processes.clone(),
    });
    done.done();
    assert_eq!(world.state(&chats[0]), ChatState::Working);
    // Knowing the process is not yet the tool having the message.
    let view = world.lib().chat(&chats[0], None).unwrap();
    assert_eq!(view.messages[0].state, MessageState::Sent);

    world.open();
    let ended = world.runner.ended.lock().unwrap().clone();
    // The run that had ended is left alone.
    assert_eq!(ended, [(processes, 0)]);
    world.open();
    assert!(world.runner.ended.lock().unwrap().is_empty());
}
