//! Builds the engine for this device and this build.

#[cfg(not(feature = "sandbox"))]
use std::path::Path;
use std::path::PathBuf;
#[cfg(not(feature = "sandbox"))]
use std::sync::Arc;

#[cfg(not(feature = "sandbox"))]
use lemnos_ai::Runner;
#[cfg(not(feature = "sandbox"))]
use lemnos_core::AiRunner;
use lemnos_core::{AppError, Engine, Platform};

/// From tauri.conf.json, by build.rs.
const VERSION: &str = env!("LEMNOS_VERSION");

const PLATFORM: Platform = if cfg!(target_os = "android") {
    Platform::Android
} else if cfg!(target_os = "macos") {
    Platform::Macos
} else {
    Platform::Other
};

#[cfg(target_os = "macos")]
fn device_name() -> String {
    whoami::devicename().unwrap_or_else(|_| "This Mac".into())
}

#[cfg(not(target_os = "macos"))]
fn device_name() -> String {
    "This phone".into()
}

/// Reaches AI from this device: a phone has endpoints only. Keys are kept in the data folder.
/// Not in the Sandbox, where all AI is made up.
#[cfg(not(feature = "sandbox"))]
fn ai(data_dir: &Path) -> Arc<dyn AiRunner> {
    let keys = data_dir.join("ai").join("keys");
    Arc::new(if cfg!(target_os = "android") {
        Runner::endpoints_only(keys)
    } else {
        Runner::new(keys)
    })
}

/// The Sandbox runs its sample modules on the device itself, on every platform. No module is
/// started: see [`start`].
#[cfg(feature = "sandbox")]
pub fn engine(data_dir: PathBuf) -> Result<Engine, AppError> {
    lemnos_sandbox::invented(data_dir, PLATFORM, VERSION, &device_name())
}

/// Starts the modules and returns when they have.
#[cfg(feature = "sandbox")]
pub fn start(engine: &Engine) {
    if let Err(e) = lemnos_sandbox::start(engine) {
        eprintln!("could not fill in the invented data: {e}");
    }
}

/// The real engine, with its modules. A phone cannot be the engine, so it has none. None is
/// started: see [`start`].
#[cfg(not(feature = "sandbox"))]
pub fn engine(data_dir: PathBuf) -> Result<Engine, AppError> {
    let ai = ai(&data_dir);
    engine_with(data_dir, ai)
}

#[cfg(not(feature = "sandbox"))]
fn engine_with(data_dir: PathBuf, ai: Arc<dyn AiRunner>) -> Result<Engine, AppError> {
    use lemnos_core::{Device, Now};

    let device = Device {
        version: VERSION.into(),
        sandbox: false,
        device_name: device_name(),
        platform: PLATFORM,
        can_be_engine: !cfg!(target_os = "android"),
        capabilities: std::collections::BTreeSet::new(),
        engine_prerequisites: Vec::new(),
        clock: Box::new(|| {
            let now = chrono::Local::now();
            Now {
                date: now.format("%Y-%m-%d").to_string(),
                time: now.format("%H:%M").to_string(),
            }
        }),
    };
    let engine = Engine::open_with_ai(data_dir, modules(), device, ai)?;
    // Chat is what Lemnos is for; a phone has no modules to turn on.
    #[cfg(not(target_os = "android"))]
    engine.enable_unless_chosen("chat")?;
    Ok(engine)
}

/// Starts the modules and returns when they have.
#[cfg(not(feature = "sandbox"))]
pub fn start(engine: &Engine) {
    engine.start_modules();
    // A profile for each harness installed here, the first time; nothing waits for it.
    let _ = engine.ai_find_profiles();
}

#[cfg(all(not(feature = "sandbox"), target_os = "android"))]
fn modules() -> Vec<Box<dyn lemnos_core::Module>> {
    Vec::new()
}

#[cfg(all(not(feature = "sandbox"), not(target_os = "android")))]
fn modules() -> Vec<Box<dyn lemnos_core::Module>> {
    // Claude, Codex and Command Code, and own addresses.
    let runner = lemnos_ai::chat_runner(Arc::new(lemnos_harness::Harnesses::new()));
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    vec![Box::new(lemnos_chat_module::ChatModule::new(runner, home))]
}

// A production build must start whatever it finds, with a runner that runs no tools as much as
// with one that does.
#[cfg(all(test, not(feature = "sandbox")))]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::fs;

    use lemnos_ai::Runner;

    use super::*;

    fn starts(data: &Path) -> Engine {
        let ai = Arc::new(Runner::endpoints_only(data.join("keys")));
        let engine = engine_with(data.to_owned(), ai).unwrap();
        engine.start_modules();
        engine
    }

    #[test]
    fn settings_that_cannot_be_read_are_said_and_do_not_stop_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("settings.toml")).unwrap();
        let engine = starts(dir.path());
        assert!(engine.info().notice.unwrap().contains("settings"));
        assert!(engine.query("chat", "list", serde_json::json!({})).is_ok());
    }

    #[test]
    fn settings_from_a_newer_lemnos_or_a_data_folder_that_cannot_be_written_do_not_stop_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("settings.toml"), "version = 99\n").unwrap();
        assert!(starts(dir.path()).info().notice.is_some());
        let file = dir.path().join("in-the-way");
        fs::write(&file, "").unwrap();
        assert!(starts(&file).info().notice.is_some());
    }

    #[test]
    fn a_tool_profile_on_a_device_without_tools_does_not_stop_it() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("settings.toml"),
            "version = 1\n[ai]\ndefault = \"a\"\n[[ai.connections]]\nid = \"a\"\nname = \"Claude\"\nkind = \"tool\"\ntool = \"claude\"\n",
        )
        .unwrap();
        assert!(
            starts(dir.path())
                .query("chat", "list", serde_json::json!({}))
                .is_ok()
        );
    }

    // Invented, in the form v0.1.0 saved them.
    #[test]
    fn the_settings_of_the_first_release_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("settings.toml"),
            "version = 1\n[core]\ntheme = \"dark\"\nquietFrom = \"21:30\"\nkeepActivity = \"days90\"\n[chat]\nenabled = false\n[ai]\ndefault = \"a\"\n[[ai.connections]]\nid = \"a\"\nname = \"Claude\"\nkind = \"tool\"\ntool = \"claude\"\n",
        )
        .unwrap();
        let engine = starts(dir.path());
        assert_eq!(engine.info().notice, None);
        let core = serde_json::to_value(engine.settings()).unwrap();
        let view = engine.ai_view();
        assert_eq!(view.connections.len(), 1);
        assert!(view.connections[0].is_default);
        // Chat was turned off, and stays so.
        assert!(engine.query("chat", "list", serde_json::json!({})).is_err());
        assert_eq!(core["theme"], "dark");
        assert_eq!(core["quietFrom"], "21:30");
    }
}
