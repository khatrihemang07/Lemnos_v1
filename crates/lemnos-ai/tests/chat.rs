//! An own address as a chat's runner.
// Tests may stop on the spot.
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use lemnos_harness::{
    Ending, EventSink, Harness, ProfileAccess, RunEvent, RunHandle, RunRequest, Runner,
};

struct NoTools;

impl Runner for NoTools {
    fn end_left_over(&self, _: &[lemnos_harness::ProcessId]) {}

    fn start(&self, _: RunRequest, _: EventSink) -> Box<dyn RunHandle> {
        unreachable!("an own address never reaches the tools")
    }
}

/// Serves one request, and tells what was asked.
fn serve(status: &'static str, answer: &'static str) -> (String, mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let (tell, asked) = mpsc::channel();
    thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&stream);
        let (mut head, mut length) = (String::new(), 0);
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
            head.push_str(&line);
            if line == "\r\n" {
                break;
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        tell.send(head + &String::from_utf8_lossy(&body)).unwrap();
        let length = answer.len();
        write!(
            &stream,
            "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{answer}"
        )
        .unwrap();
    });
    (url, asked)
}

fn run(url: String) -> Vec<RunEvent> {
    let request = RunRequest {
        chat: String::new(),
        profile: ProfileAccess {
            harness: Harness::Address,
            url: Some(url),
            key: Some("sample-key".into()),
            ..ProfileAccess::default()
        },
        model: Some("sample".into()),
        folder: "/".into(),
        session: None,
        prompt: "Name a fruit.".into(),
    };
    let (send, events) = mpsc::channel();
    let handle = lemnos_ai::chat_runner(Arc::new(NoTools)).start(
        request,
        Box::new(move |event| {
            let _ = send.send(event);
        }),
    );
    handle.wait();
    events
        .recv_timeout(Duration::from_secs(5))
        .into_iter()
        .chain(events.try_iter())
        .collect()
}

#[test]
fn an_own_address_answers_with_no_steps() {
    let (url, asked) = serve(
        "200 OK",
        r#"{"model":"sample","choices":[{"message":{"content":"Fig."}}],
            "usage":{"prompt_tokens":9,"completion_tokens":2}}"#,
    );
    let events = run(url);
    let asked = asked.recv().unwrap();
    assert!(asked.contains("Bearer sample-key") && asked.contains("Name a fruit."));
    assert!(events.contains(&RunEvent::Answer {
        text: "Fig.".into()
    }));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, RunEvent::Step { .. } | RunEvent::Session { .. }))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, RunEvent::Usage { usage } if usage.output == 2))
    );
    assert_eq!(
        events.last(),
        Some(&RunEvent::Ended {
            outcome: Ending::Done,
            reason: None
        })
    );
}

#[test]
fn a_reached_limit_is_said_to_be_one() {
    let (url, _asked) = serve("429 Too Many Requests", "{}");
    let events = run(url);
    assert!(events.contains(&RunEvent::Limit { resets_at: None }));
    assert!(matches!(
        events.last(),
        Some(RunEvent::Ended {
            outcome: Ending::Failed,
            reason: Some(_)
        })
    ));
}
