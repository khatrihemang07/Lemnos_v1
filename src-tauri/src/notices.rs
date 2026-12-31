//! What the Mac and the phone share about notices: what the interface can ask and say, and the
//! pace of the watching. The rules are in `lemnos-notices`.

use std::sync::mpsc::Receiver;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use chrono::Timelike;
use lemnos_core::Changes;
use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// Told to the interface when a notice was clicked or tapped, with the chat's id.
const OPEN_CHAT: &str = "open-chat";

/// Whether the system lets notices be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// It does.
    Granted,
    /// The person or the system refused.
    Denied,
    /// Not asked yet.
    Prompt,
    /// This build cannot show any.
    Unavailable,
}

/// What Settings shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Status {
    /// Whether notices are allowed.
    pub permission: Permission,
    /// Whether the system restricts Lemnos in the background, so that notices may not come.
    pub restricted: bool,
}

struct Screen {
    shown: Option<String>,
    tapped: Option<String>,
}

static SCREEN: Mutex<Screen> = Mutex::new(Screen {
    shown: None,
    tapped: None,
});

fn screen() -> MutexGuard<'static, Screen> {
    SCREEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The interface says which chat it shows.
pub fn shown(chat: Option<String>) {
    screen().shown = chat;
}

/// The chat on the interface's screen.
pub fn now_shown() -> Option<String> {
    screen().shown.clone()
}

/// The chat of the last notice opened, once.
pub fn take_tapped() -> Option<String> {
    screen().tapped.take()
}

/// A notice was opened. Kept too, for an interface that is not yet listening.
pub fn tapped(app: Option<&AppHandle>, chat: String) {
    screen().tapped = Some(chat.clone());
    if let Some(app) = app
        && let Err(e) = app.emit(OPEN_CHAT, chat)
    {
        eprintln!("could not tell the interface to open a chat: {e}");
    }
}

/// Whether the system allows notices here, asking for that first if told to.
pub fn status(app: &AppHandle, ask: bool) -> Status {
    #[cfg(desktop)]
    return crate::desktop::notify::status(app, ask);
    #[cfg(target_os = "android")]
    {
        // Android tells of the answer through the activity.
        let _ = app;
        crate::phone::android::notice_status(ask)
    }
}

/// Whether what changed can have ended a run or changed a notice setting.
pub fn bears_on(changes: &Changes) -> bool {
    changes
        .modules()
        .is_none_or(|modules| modules.iter().any(|m| m == lemnos_notices::MODULE))
}

/// The minute of the day here, for quiet hours.
pub fn minute_now() -> u16 {
    let now = chrono::Local::now();
    u16::try_from(now.hour() * 60 + now.minute()).unwrap_or_default()
}

/// Looks once for each burst of pokes, then rests as long as the look asks, so that a stream of
/// changes costs a bounded number of looks and its last change is still seen.
pub fn watch(pokes: &Receiver<()>, mut look: impl FnMut() -> Duration) {
    while pokes.recv().is_ok() {
        while pokes.try_recv().is_ok() {}
        std::thread::sleep(look());
    }
}
