//! Messages that call a skill, a model left to the tool, and the line for the terminal.
#![allow(clippy::unwrap_used)]

mod common;

use common::{World, message};
use lemnos_chat::{RunEvent, Send};
use serde_json::json;

fn skill(chat: Option<&str>, text: &str, name: &str) -> Send {
    Send {
        skill: Some(name.into()),
        ..message(chat, text)
    }
}

fn to(mut send: Send, profile: &str) -> Send {
    send.profile = Some(profile.into());
    send
}

#[test]
fn each_tool_gets_its_own_form_and_the_person_keeps_theirs() {
    let world = World::new();
    for (profile, asked) in [
        ("amber", "/tdd write tests"),
        ("birch", "$tdd write tests"),
        ("cedar", "/tdd write tests"),
    ] {
        let send = to(skill(None, "/tdd write tests", "tdd"), profile);
        let chat = world.lib().send(send).unwrap();
        let run = world.runner.last();
        assert_eq!(run.request.prompt, asked);
        run.done();
        let view = world.lib().chat(&chat, None).unwrap();
        assert_eq!(view.messages[0].text, "/tdd write tests");
    }
    // Without the field, what was typed goes as it is, to any tool.
    world
        .lib()
        .send(to(message(None, "/tmp/a.txt"), "birch"))
        .unwrap();
    assert_eq!(world.runner.last().request.prompt, "/tmp/a.txt");
}

#[test]
fn a_skill_must_be_what_the_message_begins_with() {
    let world = World::new();
    for (text, name) in [
        ("please /tdd", "tdd"),
        ("/tddx", "tdd"),
        ("/a b", "a b"),
        ("/", ""),
    ] {
        assert!(world.lib().send(skill(None, text, name)).is_err(), "{text}");
    }
    assert_eq!(world.runner.count(), 0);
}

#[test]
fn a_message_with_a_skill_is_a_run_of_its_own() {
    let world = World::new();
    let chat = world.start("first");
    world.say(&chat, "second");
    world
        .lib()
        .send(skill(Some(&chat), "/tdd third", "tdd"))
        .unwrap();
    world.say(&chat, "fourth");
    world.say(&chat, "fifth");
    let mut asked = Vec::new();
    for n in 0..4 {
        assert_eq!(world.runner.count(), n + 1);
        asked.push(world.runner.run(n).request.prompt.clone());
        world
            .runner
            .run(n)
            .emit(RunEvent::Session { id: "s".into() });
        world.runner.run(n).done();
    }
    assert_eq!(asked, ["first", "second", "/tdd third", "fourth\n\nfifth"]);
    assert_eq!(world.runner.count(), 4);
}

#[test]
fn a_run_that_never_reached_the_tool_holds_what_waits_behind_it() {
    let world = World::new();
    let chat = world.lib().send(skill(None, "/tdd now", "tdd")).unwrap();
    world.say(&chat, "then this");
    // Tried once more on its own, then everything waits.
    world.runner.run(0).end(lemnos_chat::Ending::Failed);
    world.runner.run(1).end(lemnos_chat::Ending::Failed);
    assert_eq!(world.runner.count(), 2);
    world.lib().carry_on(&chat).unwrap();
    assert_eq!(world.runner.last().request.prompt, "/tdd now");
}

#[test]
fn a_hand_over_begins_with_the_skill_and_keeps_what_the_person_saw() {
    let world = World::new();
    let chat = world.start("first");
    world
        .runner
        .last()
        .emit(RunEvent::Session { id: "s".into() });
    world.runner.last().done();
    let send = to(skill(Some(&chat), "/tdd second", "tdd"), "birch");
    world.lib().send(send).unwrap();
    let prompt = world.runner.last().request.prompt.clone();
    assert!(prompt.starts_with("$tdd second\n"), "{prompt}");
    assert!(prompt.contains("User: first"));
    world.runner.last().done();
    world.lib().give_to(&chat, "amber", None).unwrap();
    world.say(&chat, "third");
    let prompt = world.runner.last().request.prompt.clone();
    assert!(prompt.contains("User: /tdd second"), "{prompt}");
}

#[test]
fn no_model_is_named_unless_one_was_picked() {
    let world = World::new();
    let chat = world.start("first");
    assert_eq!(world.runner.last().request.model, None);
    world.runner.last().done();
    let mut send = to(message(Some(&chat), "second"), "amber");
    send.model = Some("sample-model".into());
    world.lib().send(send).unwrap();
    assert_eq!(
        world.runner.last().request.model.as_deref(),
        Some("sample-model")
    );
    world.runner.last().done();
    // Said without a profile, the model stays.
    world.say(&chat, "third");
    assert_eq!(
        world.runner.last().request.model.as_deref(),
        Some("sample-model")
    );
    world.runner.last().done();
    // With the profile and no model, the tool's own again.
    world
        .lib()
        .send(to(message(Some(&chat), "fourth"), "amber"))
        .unwrap();
    assert_eq!(world.runner.last().request.model, None);
}

#[test]
fn the_terminal_line_needs_a_session_of_the_chats_own_ai() {
    let world = World::new();
    let chat = world.start("first");
    let ask = || {
        world
            .lib()
            .query("terminalCommand", json!({ "chat": chat }))
    };
    assert_eq!(
        ask().unwrap_err().to_string(),
        "This chat has no session yet."
    );
    world
        .runner
        .last()
        .emit(RunEvent::Session { id: "s-1".into() });
    world.runner.last().done();
    let line = ask().unwrap();
    let line = line.as_str().unwrap();
    assert!(line.starts_with("cd "), "{line}");
    assert!(
        line.ends_with(" && claude --dangerously-skip-permissions --resume s-1"),
        "{line}"
    );
    world.lib().give_to(&chat, "birch", None).unwrap();
    assert!(ask().is_err());
}

#[test]
fn only_a_picked_model_is_chosen_however_the_run_names_one() {
    let world = World::new();
    let chat = world.start("first");
    let row = || world.lib().chat(&chat, None).unwrap().chat;
    let report = || {
        world.runner.last().emit(RunEvent::Model {
            model: "reported-model".into(),
        });
        world.runner.last().done();
    };
    report();
    assert_eq!(row().model.as_deref(), Some("reported-model"));
    assert_eq!(row().chosen, None);
    world.say(&chat, "second");
    assert_eq!(world.runner.last().request.model, None);
    report();
    let mut send = to(message(Some(&chat), "third"), "amber");
    send.model = Some("picked-model".into());
    world.lib().send(send).unwrap();
    report();
    assert_eq!(row().chosen.as_deref(), Some("picked-model"));
}
