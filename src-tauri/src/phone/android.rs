//! The phone's link to Android: what `LinkPlugin.kt` is asked for, what `LinkBridge.kt` says
//! when Lemnos comes to the front or leaves and when the network changes, and both ways with
//! `Notices.kt`. The link and the watching belong to the process, not to the activity, since
//! `NoticeService` runs them when there is none.
// JNI finds these functions by their names, which Rust counts as unsafe to promise.
#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jni::objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue};
use jni::sys::jboolean;
use jni::{JNIEnv, JavaVM};
use lemnos_core::{AppError, Engine, ErrorCode};
use lemnos_link::{Companion, Pace, Vault};
use lemnos_notices::Posting;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tauri::plugin::mobile::PluginInvokeError;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, Wry};

use super::notices::{Android, Now, Watch};
use super::{EngineLink, Phone};
use crate::host_api::Host;
use crate::notices::{self, Permission};

struct Kotlin(PluginHandle<Wry>);

/// Registers `LinkPlugin.kt`.
pub fn plugin() -> TauriPlugin<Wry> {
    Builder::new("lemnos-android")
        .setup(|app, api| {
            let handle = api.register_android_plugin("com.hemang.lemnos", "LinkPlugin")?;
            app.manage(Kotlin(handle));
            Ok(())
        })
        .build()
}

#[derive(Deserialize)]
struct Name {
    name: String,
}

#[derive(Deserialize)]
struct Key {
    key: Vec<u8>,
}

#[derive(Deserialize)]
struct Scanned {
    link: String,
}

fn ask<T: DeserializeOwned>(
    handle: &PluginHandle<Wry>,
    command: &str,
    payload: Value,
) -> Result<T, AppError> {
    handle
        .run_mobile_plugin(command, payload)
        .map_err(|e| match e {
            // Kotlin's rejections are sentences for the user.
            PluginInvokeError::InvokeRejected(rejected) => {
                AppError::validation(rejected.message.unwrap_or_default())
            }
            other => AppError {
                details: Some(other.to_string()),
                ..AppError::new(ErrorCode::Internal, "Something went wrong.")
            },
        })
}

/// Hands a link, already checked, to whichever app on the phone opens it.
pub(crate) fn open_link(app: &AppHandle, url: &str) -> Result<(), AppError> {
    let kotlin = app.state::<Kotlin>();
    ask::<Value>(&kotlin.0, "openLink", serde_json::json!({ "url": url })).map(|_| ())
}

pub(crate) fn open_notice_settings(app: &AppHandle, background: bool) -> Result<(), AppError> {
    let kotlin = app.state::<Kotlin>();
    let page = serde_json::json!({ "background": background });
    ask::<Value>(&kotlin.0, "noticeSettings", page).map(|_| ())
}

/// The saved copy's key and the phone's name, fetched once at launch.
struct Keys {
    key: Result<[u8; 32], AppError>,
    name: String,
}

impl Vault for Keys {
    fn key(&self) -> Result<[u8; 32], AppError> {
        self.key.clone()
    }

    fn device_name(&self) -> String {
        self.name.clone()
    }
}

/// What Android said, kept because it speaks before the app is set up.
struct Early {
    front: bool,
    /// Whether an activity has ever said where it is.
    activity: bool,
    #[cfg(feature = "sandbox")]
    link: Option<String>,
}

static EARLY: Mutex<Early> = Mutex::new(Early {
    front: true,
    activity: false,
    #[cfg(feature = "sandbox")]
    link: None,
});

static PHONE: OnceLock<(AppHandle, Arc<dyn Host>)> = OnceLock::new();
static COMPANION: OnceLock<Arc<Companion>> = OnceLock::new();
/// Wakes the watching of notices.
static POKE: OnceLock<Sender<()>> = OnceLock::new();
/// `Notices.kt`, once it has said it is there.
static NOTICES: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

/// Between two looks, in front and behind.
const PACE: (Duration, Duration) = (Duration::from_secs(1), Duration::from_secs(5));

/// The one link to the Mac, opened by whichever comes first, the app or the service.
fn companion(data_dir: &Path, vault: Keys) -> Arc<Companion> {
    Arc::clone(COMPANION.get_or_init(|| {
        let companion = Arc::new(Companion::open(
            data_dir.join("link"),
            crate::SANDBOX,
            Arc::new(vault),
            Pace::default(),
        ));
        companion.foreground(early().front);
        notices::keep_in(data_dir);
        watch_runs(&companion, data_dir.to_owned());
        companion
    }))
}

pub fn poke() {
    if let Some(poke) = POKE.get() {
        // Fails only if the watching has stopped.
        let _ = poke.send(());
    }
}

/// Watches the Mac's runs for as long as the process lives.
fn watch_runs(companion: &Arc<Companion>, data_dir: PathBuf) {
    let (send, pokes) = mpsc::channel();
    let _ = POKE.set(send);
    companion.on_change(|changes| {
        if notices::bears_on(changes) {
            // Android may sleep again before the look is done.
            if !early().front {
                tell_kotlin(|env, notices| {
                    env.call_method(notices, "awake", "()V", &[]).map(|_| ())
                });
            }
            poke();
        }
    });
    let link = Arc::clone(companion);
    std::thread::spawn(move || {
        let mut watch = Watch::open(data_dir);
        notices::watch(&pokes, move || {
            let front = early().front;
            let open = notices::now_shown().filter(|_| front);
            let android = Device(Arc::clone(&link));
            let at = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
            let now = Now {
                at,
                minute: notices::minute_now(),
                minute_of: notices::minute_of,
                open: open.as_deref(),
            };
            watch.look(&link, &android, notices::on(), &now);
            if front { PACE.0 } else { PACE.1 }
        });
    });
    poke();
}

/// Calls into `Notices.kt`, from any thread.
fn tell_kotlin<T>(work: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let (vm, notices) = NOTICES.get()?;
    let mut env = vm.attach_current_thread().ok()?;
    let answer = work(&mut env, notices.as_obj());
    if answer.is_err() {
        // Left pending, an exception would end the app at the next call.
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    answer.ok()
}

fn permission() -> Permission {
    let said = tell_kotlin(|env, notices| {
        let said = env
            .call_method(notices, "permission", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(String::from(env.get_string(&JString::from(said))?))
    });
    match said.as_deref() {
        Some("granted") => Permission::Granted,
        Some("denied") => Permission::Denied,
        Some("prompt") => Permission::Prompt,
        _ => Permission::Unavailable,
    }
}

fn ask_permission() {
    tell_kotlin(|env, notices| env.call_method(notices, "ask", "()V", &[]).map(|_| ()));
}

/// What the phone may do about Lemnos while its screen is off.
pub struct Asleep {
    /// Whether Lemnos is exempt from battery optimisation.
    pub exempt: bool,
    /// The last time the phone was found to have held Lemnos back: for how long, and when.
    pub paused: Option<(u64, i64)>,
}

/// Read from `Notices.kt`.
pub fn asleep() -> Asleep {
    let long = |name: &str| {
        tell_kotlin(|env, notices| env.call_method(notices, name, "()J", &[])?.j()).unwrap_or(0)
    };
    let exempt = tell_kotlin(|env, notices| env.call_method(notices, "exempt", "()Z", &[])?.z());
    let seconds = u64::try_from(long("pausedSeconds")).unwrap_or(0);
    Asleep {
        exempt: exempt.unwrap_or(false),
        paused: (seconds > 0).then(|| (seconds, long("pausedAt"))),
    }
}

/// Opens Android's own question whether to exempt Lemnos from battery optimisation.
pub(crate) fn ask_exemption(app: &AppHandle) -> Result<(), AppError> {
    let kotlin = app.state::<Kotlin>();
    ask::<Value>(&kotlin.0, "batteryExemption", Value::Null).map(|_| ())
}

/// Whether the system allows notices, asking first if told to and it has not been asked; and
/// whether it restricts Lemnos in the background.
pub fn permission_and_restriction(ask: bool) -> (Permission, bool) {
    if ask && permission() == Permission::Prompt {
        ask_permission();
    }
    poke();
    let restricted =
        tell_kotlin(|env, notices| env.call_method(notices, "restricted", "()Z", &[])?.z());
    (permission(), restricted.unwrap_or(false))
}

/// Android, as the watching sees it.
struct Device(Arc<Companion>);

impl Android for Device {
    fn permission(&self) -> Permission {
        permission()
    }

    fn keep(&self, on: bool) {
        self.0.listen(on);
        let front = jboolean::from(early().front);
        tell_kotlin(|env, notices| {
            let on = JValue::Bool(on.into());
            env.call_method(notices, "keep", "(ZZ)V", &[on, JValue::Bool(front)])
                .map(|_| ())
        });
    }

    fn clear(&self) {
        tell_kotlin(|env, notices| env.call_method(notices, "clear", "()V", &[]).map(|_| ()));
    }

    fn shown(&self) -> Vec<String> {
        tell_kotlin(|env, notices| {
            let said = env
                .call_method(notices, "shown", "()Ljava/lang/String;", &[])?
                .l()?;
            Ok(String::from(env.get_string(&JString::from(said))?))
        })
        .map(|said| said.lines().map(str::to_owned).collect())
        .unwrap_or_default()
    }

    fn cancel(&self, chat: &str) {
        tell_kotlin(|env, notices| {
            let chat = env.new_string(chat)?;
            let chat = [JValue::Object(&chat)];
            env.call_method(notices, "cancel", "(Ljava/lang/String;)V", &chat)
                .map(|_| ())
        });
    }

    fn working(&self, on: bool) {
        tell_kotlin(|env, notices| {
            let on = [JValue::Bool(on.into())];
            env.call_method(notices, "working", "(Z)V", &on).map(|_| ())
        });
    }

    fn late(&self, ended: i64) {
        tell_kotlin(|env, notices| {
            let ended = [JValue::Long(ended)];
            env.call_method(notices, "late", "(J)V", &ended).map(|_| ())
        });
    }

    fn post(&self, posting: &Posting, mac: &str) {
        tell_kotlin(|env, notices| {
            let chat = env.new_string(&posting.chat)?;
            let title = env.new_string(&posting.title)?;
            let text = env.new_string(&posting.text)?;
            let public = env.new_string(&posting.public)?;
            let mac = env.new_string(mac)?;
            let sign = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;\
                        Ljava/lang/String;Ljava/lang/String;)V";
            let parts = [&chat, &title, &text, &public, &mac].map(|part| JValue::Object(part));
            env.call_method(notices, "post", sign, &parts).map(|_| ())
        });
    }
}

fn early() -> MutexGuard<'static, Early> {
    EARLY.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Builds the phone's host and tells the interface when the link has news.
pub fn start(app: &AppHandle, engine: Arc<Engine>) -> Arc<dyn Host> {
    let handle = app.state::<Kotlin>().0.clone();
    let name = ask::<Name>(&handle, "deviceName", Value::Null)
        .map_or_else(|_| "Android phone".into(), |n| n.name);
    let key = ask::<Key>(&handle, "dataKey", Value::Null).and_then(|k| {
        k.key
            .try_into()
            .map_err(|_| AppError::new(ErrorCode::Internal, "The key has the wrong size."))
    });
    let vault = Keys {
        key,
        name: name.clone(),
    };
    let companion = companion(engine.data_dir(), vault);
    let scan = move || ask::<Scanned>(&handle, "scan", Value::Null).map(|scanned| scanned.link);
    let host: Arc<dyn Host> = Arc::new(Phone {
        engine,
        link: Arc::clone(&companion),
        name,
        sandbox: crate::SANDBOX,
        scan: Box::new(scan),
    });

    watch(app, &companion);
    let _ = PHONE.set((app.clone(), Arc::clone(&host)));
    companion.foreground(early().front);
    #[cfg(feature = "sandbox")]
    {
        let link = early().link.take();
        if let Some(link) = link {
            pair(app.clone(), Arc::clone(&host), link);
        }
    }
    host
}

/// `checking` while a lost answer is asked for again; `device-changed` when this device's standing
/// changes, `engine-changed` with what was touched otherwise.
fn watch(app: &AppHandle, companion: &Arc<Companion>) {
    let told = app.clone();
    companion.on_checking(move || {
        if let Err(e) = told.emit("checking", ()) {
            eprintln!("could not tell the interface it is checking: {e}");
        }
    });
    let app = app.clone();
    let weak = Arc::downgrade(companion);
    let last = Mutex::new(EngineLink::status(companion));
    companion.on_change(move |changes| {
        let Some(companion) = weak.upgrade() else {
            return;
        };
        let status = EngineLink::status(&companion);
        let mut last = last.lock().unwrap_or_else(PoisonError::into_inner);
        let said = if *last == status {
            app.emit(crate::CHANGED, changes)
        } else {
            app.emit("device-changed", ())
        };
        *last = status;
        if let Err(e) = said {
            eprintln!("could not tell the interface about a change: {e}");
        }
    });
}

/// Pairs off the main thread with a link the test hook handed over.
#[cfg(feature = "sandbox")]
fn pair(app: AppHandle, host: Arc<dyn Host>, link: String) {
    std::thread::spawn(move || {
        let paired = host.pair_link(&link);
        if let Err(e) = &paired {
            let note = serde_json::json!({ "message": super::failure_line(e) });
            // Nothing to do if even the log cannot be written.
            let _ = ask::<Value>(&app.state::<Kotlin>().0, "warn", note);
        }
        if let Err(e) = app.emit("device-changed", ()) {
            eprintln!("could not tell the interface about a change: {e}");
        }
    });
}

/// `LinkBridge.nativeForeground(front)`: `onStart` is true, `onStop` false.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_LinkBridge_nativeForeground(
    _env: JNIEnv,
    _class: JClass,
    front: jboolean,
) {
    let front = front != 0;
    {
        let mut early = early();
        early.front = front;
        early.activity = true;
    }
    if let Some(companion) = COMPANION.get() {
        companion.foreground(front);
        poke();
    }
}

/// `LinkBridge.nativeNetworkChanged()`.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_LinkBridge_nativeNetworkChanged(
    _env: JNIEnv,
    _class: JClass,
) {
    if let Some(companion) = COMPANION.get() {
        companion.network_changed();
        // Also what an alarm asks for: a look, so that what ended meanwhile is told.
        poke();
    }
}

/// `SandboxPairing.nativeSandboxPair(link)`: pairing without a camera, for testing. Not in the
/// real app.
#[cfg(feature = "sandbox")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_SandboxPairing_nativeSandboxPair(
    mut env: JNIEnv,
    _class: JClass,
    link: jni::objects::JString,
) {
    let Ok(link) = env.get_string(&link).map(String::from) else {
        return;
    };
    match PHONE.get() {
        Some((app, host)) => pair(app.clone(), Arc::clone(host), link),
        None => early().link = Some(link),
    }
}

/// `Notices.nativeAttach()`: from now on it can be called.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_Notices_nativeAttach(env: JNIEnv, this: JObject) {
    let Ok((vm, this)) = env
        .get_java_vm()
        .and_then(|vm| Ok((vm, env.new_global_ref(this)?)))
    else {
        return;
    };
    let _ = NOTICES.set((vm, this));
}

/// `Notices.nativeListen(dataDir, key, name)`: the service is running, perhaps with no activity
/// since the process began. Opens the link if nothing has, and looks.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_Notices_nativeListen(
    mut env: JNIEnv,
    _this: JObject,
    data_dir: JString,
    key: JByteArray,
    name: JString,
) {
    let text = |env: &mut JNIEnv, value: &JString| env.get_string(value).map(String::from);
    let (Ok(data_dir), Ok(name), Ok(key)) = (
        text(&mut env, &data_dir),
        text(&mut env, &name),
        env.convert_byte_array(&key),
    ) else {
        return;
    };
    let Ok(key) = <[u8; 32]>::try_from(key) else {
        return;
    };
    {
        let mut early = early();
        early.front &= early.activity;
    }
    companion(Path::new(&data_dir), Keys { key: Ok(key), name });
    poke();
}

/// `Notices.nativeOpened(chat, mac)`: a chat's notice was tapped.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_Notices_nativeOpened(
    mut env: JNIEnv,
    _this: JObject,
    chat: JString,
    mac: JString,
) {
    let text = |env: &mut JNIEnv, value: &JString| env.get_string(value).map(String::from);
    let (Ok(chat), Ok(mac)) = (text(&mut env, &chat), text(&mut env, &mac)) else {
        return;
    };
    // The notice over several opens nothing in particular.
    if chat.is_empty() {
        return;
    }
    // Asking the Mac takes a moment, and at a cold start the link is not there yet.
    std::thread::spawn(move || {
        let (app, _) = PHONE.wait();
        if let Some(companion) = COMPANION.get() {
            let lands = super::notices::lands(companion, &chat, &mac);
            notices::tapped(Some(app), lands);
        }
    });
}

/// `Notices.nativeAnswered()`: the person answered the question about notices.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_hemang_lemnos_Notices_nativeAnswered(_env: JNIEnv, _this: JObject) {
    if let Some((app, _)) = PHONE.get()
        && let Err(e) = app.emit("notices-changed", ())
    {
        eprintln!("could not tell the interface about notices: {e}");
    }
    poke();
}
