//! The dev server, over real connections.
// Test helpers may stop the test on the spot.
#![allow(clippy::unwrap_used)]

use std::io::{Read, Write};
use std::net::TcpStream;

use lemnos_core::Platform;
use lemnos_sandbox::serve::Server;
use serde_json::{Value, json};

struct Running {
    port: u16,
    _dir: tempfile::TempDir,
}

fn start() -> Running {
    let dir = tempfile::tempdir().unwrap();
    let dist = dir.path().join("dist");
    std::fs::create_dir_all(dist.join("assets")).unwrap();
    std::fs::write(dist.join("index.html"), "<title>Lemnos</title>").unwrap();
    std::fs::write(dist.join("assets/app.js"), "let a;").unwrap();
    std::fs::write(dir.path().join("secret.txt"), "secret").unwrap();
    let engine = lemnos_sandbox::engine(
        dir.path().join("data"),
        Platform::Macos,
        "0.1.0",
        "Test",
        std::sync::Arc::new(lemnos_sandbox::SampleAi::new(std::time::Duration::ZERO)),
        lemnos_sandbox::Chats::Invented,
    )
    .unwrap();
    let server = Server::bind(0, engine, dist, false).unwrap();
    let port = server.port();
    std::thread::spawn(move || server.run());
    Running { port, _dir: dir }
}

/// Sends raw bytes and returns (status, body).
fn send(port: u16, request: &[u8]) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream.write_all(request).unwrap();
    let mut reply = Vec::new();
    // The server may reset a connection it has refused before reading everything.
    let _ = stream.read_to_end(&mut reply);
    let reply = String::from_utf8_lossy(&reply).into_owned();
    let (head, body) = reply.split_once("\r\n\r\n").unwrap();
    assert!(
        !head.to_ascii_lowercase().contains("access-control-allow"),
        "{head}"
    );
    (
        head.split(' ').nth(1).unwrap().parse().unwrap(),
        body.into(),
    )
}

fn post(port: u16, headers: &str, body: &str) -> (u16, String) {
    let request = format!(
        "POST /call HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    send(port, request.as_bytes())
}

fn headers(host: &str, extra: &str) -> String {
    format!("Host: {host}\r\nContent-Type: application/json\r\n{extra}")
}

const HOME: &str = r#"{"method":"home","params":null}"#;

#[test]
fn calls_answer_with_the_result_or_an_app_error() {
    let server = start();
    let ok = headers("127.0.0.1:47932", "");
    let (status, body) = post(server.port, &ok, HOME);
    assert_eq!(status, 200);
    let home: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(home["now"]["time"], "10:20");

    for (request, status, code) in [
        (json!({"method": "nope"}), 404, "not_found"),
        (
            json!({"method": "settings_set", "params": {"patch": {"x": 1}}}),
            400,
            "validation",
        ),
    ] {
        let (got, body) = post(server.port, &ok, &request.to_string());
        let error: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((got, error["code"].as_str().unwrap()), (status, code));
        assert!(error["message"].is_string());
    }
    assert_eq!(post(server.port, &ok, "not json").0, 400);
}

#[test]
fn local_hosts_and_origins_are_accepted() {
    let server = start();
    let own = server.port;
    for extra in [
        "Origin: http://localhost:47931\r\n".to_string(),
        "Origin: http://127.0.0.1:47931\r\n".into(),
        format!("Origin: http://localhost:{own}\r\n"),
        format!("Origin: http://127.0.0.1:{own}\r\n"),
    ] {
        assert_eq!(
            post(own, &headers("localhost:47931", &extra), HOME).0,
            200,
            "{extra}"
        );
    }
    assert_eq!(post(own, &headers("localhost", ""), HOME).0, 200);
}

#[test]
fn hostile_hosts_and_origins_are_rejected() {
    let server = start();
    for host in [
        "evil.example",
        "evil.example:47932",
        "localhost.evil.example",
        "127.0.0.1.evil.example",
        "localhost:evil",
        "evil.example@localhost",
        "",
    ] {
        assert_eq!(post(server.port, &headers(host, ""), HOME).0, 403, "{host}");
    }
    for origin in [
        "http://evil.example",
        "null",
        "http://localhost:3000",
        "http://localhost",
        "https://localhost:47931",
        "http://localhost:47931.evil.example",
    ] {
        let extra = format!("Origin: {origin}\r\n");
        assert_eq!(
            post(server.port, &headers("localhost", &extra), HOME).0,
            403,
            "{origin}"
        );
    }
    let twice = headers("localhost", "Host: evil.example\r\n");
    assert_eq!(post(server.port, &twice, HOME).0, 400);
    assert_eq!(
        post(server.port, "Content-Type: application/json\r\n", HOME).0,
        403
    );
    let page = b"GET / HTTP/1.1\r\nHost: evil.example\r\n\r\n";
    assert_eq!(send(server.port, page).0, 403);
}

#[test]
fn only_json_requests_of_the_links_size_are_read() {
    let server = start();
    let port = server.port;
    for kind in [
        "text/plain",
        "application/x-www-form-urlencoded",
        "application/jsonx",
    ] {
        let head = format!("Host: localhost\r\nContent-Type: {kind}\r\n");
        assert_eq!(post(port, &head, HOME).0, 415, "{kind}");
    }
    assert_eq!(post(port, "Host: localhost\r\n", HOME).0, 415);
    let charset = "Host: localhost\r\nContent-Type: application/json; charset=utf-8\r\n";
    assert_eq!(post(port, charset, HOME).0, 200);
    // A part of a file, as the interface sends it, fits.
    let file_part = format!(
        "{{\"method\": \"home\", \"params\": null{}}}",
        " ".repeat(720_000)
    );
    assert_eq!(post(port, charset, &file_part).0, 200);
    let huge = format!(
        "POST /call HTTP/1.1\r\n{}Content-Length: 1100000\r\n\r\n",
        headers("localhost", "")
    );
    assert_eq!(send(port, huge.as_bytes()).0, 413);
    let long = format!(
        "GET / HTTP/1.1\r\nHost: localhost\r\nX: {}\r\n\r\n",
        "a".repeat(20_000)
    );
    assert_eq!(send(port, long.as_bytes()).0, 431);
    let chunked = format!(
        "POST /call HTTP/1.1\r\n{}Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
        headers("localhost", "")
    );
    assert_eq!(send(port, chunked.as_bytes()).0, 400);
}

#[test]
fn built_files_are_served_and_nothing_outside_them() {
    let server = start();
    let get = |path: &str| {
        let request = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n");
        send(server.port, request.as_bytes())
    };
    assert_eq!(get("/"), (200, "<title>Lemnos</title>".into()));
    assert_eq!(get("/assets/app.js?v=1"), (200, "let a;".into()));
    assert_eq!(get("/chat"), (200, "<title>Lemnos</title>".into()));
    assert_eq!(get("/missing.js").0, 404);
    for path in [
        "/../secret.txt",
        "/%2e%2e/secret.txt",
        "/assets/..%2f..%2fsecret.txt",
        "//etc/passwd",
    ] {
        let (status, body) = get(path);
        assert!(
            status == 404 && !body.contains("secret"),
            "{path}: {status}"
        );
    }
    assert_eq!(get("/call").0, 405);
}

#[test]
fn the_device_methods_are_answered_and_tailscale_is_never_found() {
    let server = start();
    let ok = headers("127.0.0.1:47932", "");
    let ask = |method: &str, params: Value| -> Value {
        let request = json!({"method": method, "params": params}).to_string();
        let (status, body) = post(server.port, &ok, &request);
        assert_eq!(status, 200, "{method}: {body}");
        serde_json::from_str(&body).unwrap()
    };
    let view = ask("devices_list", Value::Null);
    assert_eq!(view["devices"], json!([]));
    assert_eq!(view["browser"]["state"], "off");

    let view = ask("device_pair_start", json!({"kind": "android"}));
    // An invented address, so nothing of this computer shows on the screen.
    assert!(
        view["pairing"]["address"]
            .as_str()
            .unwrap()
            .starts_with("192.0.2.1:"),
        "{view}"
    );
    assert_eq!(
        ask("device_pair_cancel", Value::Null)["pairing"],
        Value::Null
    );

    let view = ask("browser_access_set", json!({"enabled": true}));
    assert_eq!(view["browser"]["state"], "not_installed");
    let page = ask("activity_page", Value::Null);
    assert_eq!(page["entries"][0]["title"], "Browser access");
}

/// The dev server, given real tools to find on its path and in its home folder, starts none.
#[test]
fn serve_starts_no_tool_it_could_find() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let (home, marks) = (dir.path().join("home"), dir.path().join("started"));
    let bins = home.join(".local/bin");
    std::fs::create_dir_all(&bins).unwrap();
    for tool in ["claude", "codex", "cmd", "command-code"] {
        let path = bins.join(tool);
        let script = format!("#!/bin/sh\necho {tool} >> {}\n", marks.display());
        std::fs::write(&path, script).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let mut serve = std::process::Command::new(env!("CARGO_BIN_EXE_serve"))
        .args(["--port", &port.to_string(), "--data-dir"])
        .arg(dir.path().join("data"))
        .env("HOME", &home)
        .env("PATH", format!("{}:/usr/bin:/bin", bins.display()))
        .env("SHELL", "/bin/sh")
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let ask = |method: &str, params: &str| {
        use std::io::{Read, Write};
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut stream = loop {
            match std::net::TcpStream::connect(("127.0.0.1", port)) {
                Ok(stream) => break stream,
                Err(e) => assert!(std::time::Instant::now() < until, "{e}"),
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        };
        let body = format!(r#"{{"method":"{method}","params":{params}}}"#);
        write!(
            stream,
            "POST /call HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    };
    let view = ask("ai_view", "null");
    ask("ai_found", "null");
    let id = view
        .split("\"id\":\"")
        .nth(1)
        .and_then(|s| s.split('"').next());
    ask(
        "ai_connection_test",
        &format!(r#"{{"id":"{}"}}"#, id.unwrap_or_default()),
    );
    std::thread::sleep(std::time::Duration::from_secs(2));
    let view = ask("ai_view", "null");
    let _ = serve.kill();
    let _ = serve.wait();
    assert!(view.contains("sam@example.com"), "{view}");
    assert!(
        !marks.exists(),
        "started {:?}",
        std::fs::read_to_string(&marks)
    );
}
