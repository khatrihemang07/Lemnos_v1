//! The Sandbox dev server: `serve [--port N] [--data-dir DIR] [--dist DIR] [--reset] [--real-ai] [--browser]`.
//!
//! `--browser` lets Settings, Devices serve the built interface over this Mac's Tailscale, on the
//! Sandbox's own port. Turn browser access off there before quitting, or Tailscale keeps the entry.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use lemnos_core::Platform;
use lemnos_sandbox::Chats;
use lemnos_sandbox::serve::Server;

const PORT: u16 = 47932;
/// Where the app's version is; the crates' own stays at 0.0.0.
const APP_CONF: &str = include_str!("../../../../src-tauri/tauri.conf.json");

/// The version the apps report, which the interface compares with its own.
fn app_version() -> Result<String, String> {
    serde_json::from_str::<serde_json::Value>(APP_CONF)
        .ok()
        .and_then(|conf| conf.get("version")?.as_str().map(str::to_owned))
        .ok_or_else(|| "no version in tauri.conf.json".into())
}

struct Options {
    port: u16,
    data_dir: PathBuf,
    dist: PathBuf,
    reset: bool,
    /// Use the AI tools and endpoints of this Mac. Without it, AI is made up.
    real_ai: bool,
    browsers: bool,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut options = Options {
        port: PORT,
        data_dir: std::env::temp_dir().join("lemnos-sandbox"),
        dist: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/dist-sandbox"),
        reset: false,
        real_ai: false,
        browsers: false,
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--port" => options.port = value()?.parse().map_err(|_| "--port needs a number")?,
            "--data-dir" => options.data_dir = value()?.into(),
            "--dist" => options.dist = value()?.into(),
            "--reset" => options.reset = true,
            "--real-ai" => options.real_ai = true,
            "--browser" => options.browsers = true,
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    Ok(options)
}

/// Removes only what Lemnos itself wrote, whatever folder was named.
fn reset(data_dir: &Path) -> std::io::Result<()> {
    let ignore_missing = |result: std::io::Result<()>| match result {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    ignore_missing(std::fs::remove_file(data_dir.join("settings.toml")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("modules")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("link")))?;
    ignore_missing(std::fs::remove_dir_all(data_dir.join("ai")))
}

fn run() -> Result<(), String> {
    let options = options(std::env::args().skip(1))?;
    if options.reset {
        reset(&options.data_dir).map_err(|e| format!("could not reset: {e}"))?;
    }
    let platform = if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Other
    };
    let version = app_version()?;
    let engine = if options.real_ai {
        lemnos_sandbox::engine(
            &options.data_dir,
            platform,
            &version,
            "this Mac",
            Arc::new(lemnos_ai::Runner::new(options.data_dir.join("ai/keys"))),
            Chats::Real(lemnos_ai::chat_runner(Arc::new(
                lemnos_harness::Harnesses::new(),
            ))),
        )
    } else {
        lemnos_sandbox::invented(&options.data_dir, platform, &version, "this Mac").and_then(
            |engine| {
                lemnos_sandbox::start(&engine)?;
                Ok(engine)
            },
        )
    }
    .map_err(|e| e.message)?;
    let server = Server::bind(options.port, engine, options.dist, options.browsers)
        .map_err(|e| format!("could not listen on port {}: {e}", options.port))?;
    println!("Lemnos Sandbox on http://127.0.0.1:{}", server.port());
    println!("Data in {}", options.data_dir.display());
    server.run();
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("serve: {message}");
            ExitCode::FAILURE
        }
    }
}
