//! What the Mac and the phone share about notices: what the interface can ask and say, and the
//! pace of the watching. The rules are in `lemnos-notices`.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use chrono::Timelike;
#[cfg(desktop)]
use lemnos_core::Engine;
use lemnos_core::{AppError, Changes};
#[cfg(desktop)]
use lemnos_notices::{Moment, Notice, Rules, Settings};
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
    /// Whether this device is to tell. Its own choice, off at first.
    pub on: bool,
    /// Whether notices are allowed.
    pub permission: Permission,
    /// Whether the system restricts Lemnos in the background, so that notices may not come.
    pub restricted: bool,
    /// Whether the system leaves Lemnos out of battery optimisation. Always so on a Mac.
    pub exempt: bool,
    /// How long the phone was last found to have paused Lemnos while it was to listen.
    #[serde(rename = "pausedSeconds", skip_serializing_if = "Option::is_none")]
    pub paused_seconds: Option<u64>,
    /// When that was found, in Unix milliseconds.
    #[serde(rename = "pausedAt", skip_serializing_if = "Option::is_none")]
    pub paused_at: Option<i64>,
}

/// Where this device keeps its own choice.
static FOLDER: OnceLock<PathBuf> = OnceLock::new();
const CHOICE: &str = "notices.json";

/// The device's data folder, said once at the start.
pub fn keep_in(folder: &Path) {
    let _ = FOLDER.set(folder.to_owned());
}

/// What this device chose, as kept in `folder`: off unless it says otherwise.
pub fn chosen(folder: &Path) -> bool {
    std::fs::read(folder.join(CHOICE))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .is_some_and(|kept| kept["on"] == true)
}

/// Keeps this device's choice.
pub fn choose(folder: &Path, on: bool) -> std::io::Result<()> {
    std::fs::write(folder.join(CHOICE), format!("{{\"on\":{on}}}"))
}

/// Whether this device is to tell.
pub fn on() -> bool {
    FOLDER.get().is_some_and(|folder| chosen(folder))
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

/// A notice was clicked on the Mac: its chat, or Home if that is gone.
#[cfg(desktop)]
pub fn clicked(app: Option<&AppHandle>, engine: &Engine, chat: String) {
    tapped(app, lands(engine, chat));
}

/// `chat`, or an empty one for Home if there is no such chat.
#[cfg(desktop)]
fn lands(engine: &Engine, chat: String) -> String {
    match engine.query(
        lemnos_notices::MODULE,
        "chat",
        serde_json::json!({ "id": chat }),
    ) {
        Err(e) if e.code == lemnos_core::ErrorCode::NotFound => String::new(),
        _ => chat,
    }
}

/// Sets this device's choice if one is given, and answers with where notices stand. Turning
/// them on asks the system for permission if it has not been asked; that answer is told as
/// `notices-changed`.
pub fn status(app: &AppHandle, set: Option<bool>) -> Result<Status, AppError> {
    if let Some(on) = set {
        FOLDER
            .get()
            .ok_or_else(|| std::io::Error::other("there is no data folder yet"))
            .and_then(|folder| choose(folder, on))
            .map_err(|e| AppError::io("The choice could not be saved.", e))?;
    }
    let ask = set == Some(true);
    #[cfg(desktop)]
    let (permission, restricted) = (crate::desktop::notify::permission(app, ask), false);
    #[cfg(target_os = "android")]
    let (permission, restricted) = {
        // Android tells of the answer through the activity.
        let _ = app;
        crate::phone::android::permission_and_restriction(ask)
    };
    #[cfg(target_os = "android")]
    let (exempt, paused) = {
        let asleep = crate::phone::android::asleep();
        (asleep.exempt, asleep.paused)
    };
    #[cfg(desktop)]
    let (exempt, paused) = (true, None::<(u64, i64)>);
    Ok(Status {
        on: on(),
        permission,
        restricted,
        exempt,
        paused_seconds: paused.map(|(seconds, _)| seconds),
        paused_at: paused.map(|(_, at)| at),
    })
}

/// Asks the person, in the system's own dialog, to leave Lemnos out of battery optimisation.
#[cfg(target_os = "android")]
pub fn ask_exemption(app: &AppHandle) -> Result<(), AppError> {
    crate::phone::android::ask_exemption(app)
}

/// Only phones have battery optimisation to leave.
#[cfg(not(target_os = "android"))]
pub fn ask_exemption(_app: &AppHandle) -> Result<(), AppError> {
    Err(AppError::validation("This device has nothing to ask."))
}

/// Opens the system's own page for Lemnos's notices, or for what it may do in the background.
#[cfg(target_os = "macos")]
pub fn open_settings(app: &AppHandle, _background: bool) -> Result<(), AppError> {
    open_page(&mac_settings_page(&app.config().identifier))
}

/// Opens one page of System Settings.
#[cfg(target_os = "macos")]
pub(crate) fn open_page(page: &str) -> Result<(), AppError> {
    let opened = std::process::Command::new("/usr/bin/open")
        .arg(page)
        .status();
    match opened {
        Ok(status) if status.success() => Ok(()),
        other => Err(AppError {
            details: Some(format!("{other:?}")),
            ..AppError::new(
                lemnos_core::ErrorCode::Io,
                "System Settings could not be opened.",
            )
        }),
    }
}

/// Opens the system's own page for Lemnos's notices, or for what it may do in the background.
#[cfg(target_os = "android")]
pub fn open_settings(app: &AppHandle, background: bool) -> Result<(), AppError> {
    crate::phone::android::open_notice_settings(app, background)
}

/// Lemnos has no notices on other systems.
#[cfg(not(any(target_os = "macos", target_os = "android")))]
pub fn open_settings(_app: &AppHandle, _background: bool) -> Result<(), AppError> {
    Err(AppError::validation("This system has no notices."))
}

/// System Settings, Notifications, at this app.
#[cfg(any(target_os = "macos", test))]
fn mac_settings_page(identifier: &str) -> String {
    format!("x-apple.systempreferences:com.apple.Notifications-Settings.extension?id={identifier}")
}

/// Whether what changed can have ended a run or changed a notice setting.
pub fn bears_on(changes: &Changes) -> bool {
    changes
        .modules()
        .is_none_or(|modules| modules.iter().any(|m| m == lemnos_notices::MODULE))
}

fn minutes_of_day(time: &impl Timelike) -> u16 {
    u16::try_from(time.hour() * 60 + time.minute()).unwrap_or_default()
}

/// The minute of the day here, for quiet hours.
pub fn minute_now() -> u16 {
    minutes_of_day(&chrono::Local::now())
}

/// The minute of the day here at a moment in Unix milliseconds.
pub fn minute_of(at: i64) -> u16 {
    chrono::DateTime::from_timestamp_millis(at)
        .map(|utc| minutes_of_day(&utc.with_timezone(&chrono::Local)))
        .unwrap_or_default()
}

/// One look of the Mac at its own engine. Nothing until the chat module can answer.
#[cfg(desktop)]
pub fn look_at(
    engine: &Engine,
    rules: &mut Rules,
    now: &Moment,
) -> Option<(Vec<Notice>, Settings)> {
    let page = engine
        .query(
            lemnos_notices::MODULE,
            lemnos_notices::QUERY,
            serde_json::json!({}),
        )
        .ok()?;
    let core = serde_json::to_value(engine.settings()).unwrap_or_default();
    let settings = Settings::read(&core);
    Some((rules.observe(&page, &settings, now), settings))
}

/// Between two looks of a phone, in front and behind. Behind, streaming steps would otherwise
/// have it ask the Mac all the time.
#[cfg(any(target_os = "android", test))]
pub const PACE: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(5));

/// Looks once for each burst of pokes, then rests as long as the look asks, so that a stream of
/// changes costs a bounded number of looks and its last change is still seen.
pub fn watch(pokes: &Receiver<()>, mut look: impl FnMut() -> Duration) {
    while pokes.recv().is_ok() {
        while pokes.try_recv().is_ok() {}
        std::thread::sleep(look());
    }
}

#[cfg(all(test, desktop))]
mod tests;
