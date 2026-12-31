//! The pretend AI asks, takes a message in mid-work and keeps its tool open.
#![allow(clippy::unwrap_used)]

use std::sync::mpsc;
use std::time::Duration;

use lemnos_chat::{ProfileAccess, RunEvent, RunRequest, Runner};
use lemnos_sandbox::ScriptedRunner;

#[test]
fn it_asks_hears_and_stays_open() {
    let runner = ScriptedRunner::new(Duration::from_millis(1));
    let (tell, told) = mpsc::channel();
    let request = RunRequest {
        profile: ProfileAccess::default(),
        chat: "c1".into(),
        model: None,
        folder: "/invented".into(),
        session: None,
        prompt: "ask me about the garden".into(),
    };
    let handle = runner.start(
        request,
        Box::new(move |event| {
            let _ = tell.send(event);
        }),
    );
    let next = || told.recv_timeout(Duration::from_secs(5)).unwrap();
    while !matches!(next(), RunEvent::Asked { .. }) {}
    assert!(handle.say("and the pond", "m9"));
    let answers = vec![vec!["North".into()], vec!["Beans".into(), "Basil".into()]];
    assert!(handle.answer("sample-question", answers));
    let mut took = false;
    let mut answer = String::new();
    loop {
        match next() {
            RunEvent::Took { id } => took = id == "m9",
            RunEvent::Answer { text } => answer = text,
            RunEvent::Ended { .. } => break,
            _ => {}
        }
    }
    assert!(took && answer.contains("North; Beans and Basil") && answer.contains("and the pond"));
    assert!(!handle.say("too late", "m10"));
    assert_eq!(runner.open(), ["c1"]);
    runner.close("c1");
    assert!(runner.open().is_empty());
}
