//! The Mac's notices: watches its own engine's runs and hands what is due to the system.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

use lemnos_core::Engine;
use lemnos_notices::{Moment, Rules};
use tauri::{AppHandle, Manager};

#[cfg(target_os = "macos")]
use super::mac_notices as system;
use crate::notices::{self, Permission};

/// Between two looks.
const PACE: Duration = Duration::from_secs(1);

/// Lemnos has no notices on other systems.
#[cfg(not(target_os = "macos"))]
mod system {
    use lemnos_notices::Notice;
    use tauri::AppHandle;

    use crate::notices::Permission;

    pub fn hear_clicks() {}
    pub fn answer_clicks(_app: &AppHandle) {}
    pub fn permission() -> Permission {
        Permission::Unavailable
    }
    pub fn ask(_app: &AppHandle) {}
    pub fn post(_notice: &Notice, _sound: bool) {}
}

/// Takes clicks on notices from here on, also the one that started the app.
pub fn hear_clicks() {
    system::hear_clicks();
}

/// Whether the system allows notices, asking first if told to and it has not been asked.
pub fn permission(app: &AppHandle, ask: bool) -> Permission {
    let permission = system::permission();
    if ask && permission == Permission::Prompt {
        system::ask(app);
    }
    permission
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
    system::answer_clicks(app);
    let (poke, pokes) = mpsc::channel();
    // The first look: what had ended by now is old.
    let _ = poke.send(());
    let app = app.clone();
    std::thread::spawn(move || {
        let mut rules = Rules::default();
        notices::watch(&pokes, move || {
            let shown = notices::now_shown().filter(|_| seen(&app));
            let now = Moment {
                minute: notices::minute_now(),
                minute_of: notices::minute_of,
                // The Mac hears of an end as it happens.
                not_before: 0,
                open: shown.as_deref(),
            };
            // Looked at also while off, so that turning on tells nothing from before.
            if let Some((found, settings)) = notices::look_at(&engine, &mut rules, &now)
                && notices::on()
            {
                for notice in found.into_iter().rev() {
                    system::post(&notice, settings.sound);
                }
            }
            PACE
        });
    });
    poke
}
