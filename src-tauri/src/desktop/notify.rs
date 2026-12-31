//! The Mac's notices: watches its own engine's runs and hands what is due to the system.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use lemnos_core::Engine;
use lemnos_notices::{Rules, Settings};
use serde_json::json;
use tauri::{AppHandle, Manager};

#[cfg(target_os = "macos")]
use super::mac_notices as system;
use crate::notices::{self, Permission, Status};

/// Between two looks.
const PACE: Duration = Duration::from_secs(1);

/// Lemnos has no notices on other systems.
#[cfg(not(target_os = "macos"))]
mod system {
    use lemnos_notices::Notice;
    use tauri::AppHandle;

    use crate::notices::Permission;

    pub fn start(_app: &AppHandle) {}
    pub fn permission() -> Permission {
        Permission::Unavailable
    }
    pub fn ask(_app: &AppHandle) {}
    pub fn post(_notice: &Notice, _sound: bool) {}
}

/// Whether the system allows notices, asking first if told to and it has not been asked.
pub fn status(app: &AppHandle, ask: bool) -> Status {
    let permission = system::permission();
    if ask && permission == Permission::Prompt {
        system::ask(app);
    }
    Status {
        permission,
        restricted: false,
    }
}

/// Whether the person can see the window: there, not minimised and in front.
fn seen(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|window| {
        window.is_visible().unwrap_or(false)
            && !window.is_minimized().unwrap_or(true)
            && window.is_focused().unwrap_or(false)
    })
}

/// Starts watching. Each poke means something may have ended.
pub fn start(app: &AppHandle, engine: Arc<Engine>) -> Sender<()> {
    system::start(app);
    let (poke, pokes) = mpsc::channel();
    // The first look: what had ended by now is old.
    let _ = poke.send(());
    let app = app.clone();
    std::thread::spawn(move || {
        let mut rules = Rules::default();
        notices::watch(&pokes, move || {
            // Refused until the chat module can answer, and then nothing is told.
            if let Ok(page) = engine.query(lemnos_notices::MODULE, "activity", json!({})) {
                let core = serde_json::to_value(engine.settings()).unwrap_or_default();
                let settings = Settings::read(&core);
                let open = notices::now_shown().filter(|_| seen(&app));
                let minute = notices::minute_now();
                for notice in rules.observe(&page, &settings, minute, open.as_deref()) {
                    system::post(&notice, settings.sound);
                }
            }
            PACE
        });
    });
    poke
}
