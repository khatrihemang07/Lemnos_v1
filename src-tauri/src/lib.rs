//! Lemnos's host: it builds the engine, opens one window and passes calls through. The rules
//! all live in `lemnos-core`.

use std::error::Error;
use std::sync::Arc;
use std::sync::mpsc;

use lemnos_core::{AppError, Changes, ErrorCode, Touched};
use lemnos_link::Saved;
use serde_json::Value;
#[cfg(not(desktop))]
use tauri::Emitter;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};

#[cfg(desktop)]
mod access;
#[cfg(desktop)]
mod count;
#[cfg(desktop)]
mod desktop;
#[cfg(desktop)]
mod engine_host;
#[cfg(any(desktop, test))]
mod held;
mod host;
mod host_api;
mod identity;
mod links;
mod notices;
#[cfg(all(desktop, feature = "sandbox"))]
mod pair_file;
#[cfg(any(mobile, test))]
mod phone;
#[cfg_attr(not(desktop), allow(dead_code))]
mod placement;
mod theme;
#[cfg(any(target_os = "macos", test))]
mod typing;
#[cfg(desktop)]
mod web;

use host_api::{DeviceInfo, Host};

const SANDBOX: bool = cfg!(feature = "sandbox");
/// Told to the interface when what it shows may be stale, with [`Changes`].
const CHANGED: &str = "engine-changed";

/// Restyles the Android system bars whenever the interface's theme changes.
#[cfg(target_os = "android")]
const ANDROID_BRIDGE: &str = include_str!("android_bridge.js");

/// Modules and the link may read files or wait, so nothing here runs on the main thread.
async fn blocking<T: Send + 'static>(
    host: State<'_, Arc<dyn Host>>,
    work: impl FnOnce(&dyn Host) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let host = Arc::clone(&host);
    tauri::async_runtime::spawn_blocking(move || work(host.as_ref()))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// The whole API.
#[tauri::command]
async fn call(
    host: State<'_, Arc<dyn Host>>,
    method: String,
    params: Value,
) -> Result<Value, AppError> {
    blocking(host, move |h| h.call(&method, params)).await
}

/// About the device the interface is on.
#[tauri::command]
async fn device(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| Ok(h.device())).await
}

/// What was last seen of one answer.
#[tauri::command]
async fn saved(
    host: State<'_, Arc<dyn Host>>,
    method: String,
    params: Value,
) -> Result<Option<Saved>, AppError> {
    blocking(host, move |h| Ok(h.saved(&method, params))).await
}

/// Pairs by scanning the code on the Mac.
#[tauri::command]
async fn pair_scan(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| h.pair_scan()).await
}

/// Pairs with a typed address and code.
#[tauri::command]
async fn pair_code(
    host: State<'_, Arc<dyn Host>>,
    address: Option<String>,
    code: String,
) -> Result<DeviceInfo, AppError> {
    blocking(host, move |h| h.pair_code(address.as_deref(), &code)).await
}

/// Stops being a companion.
#[tauri::command]
async fn pair_leave(host: State<'_, Arc<dyn Host>>) -> Result<DeviceInfo, AppError> {
    blocking(host, |h| h.pair_leave()).await
}

/// Opens a link outside Lemnos: a page in the browser, or a new mail.
#[tauri::command]
async fn open_link(app: tauri::AppHandle, url: String) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || links::open(&app, &url))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// Where this device's notices stand; with `on`, sets whether it is to tell, asking the person
/// for permission when turned on.
#[tauri::command]
async fn notices(app: tauri::AppHandle, on: Option<bool>) -> Result<notices::Status, AppError> {
    tauri::async_runtime::spawn_blocking(move || notices::status(&app, on))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// Opens the system's page where notices are allowed, or with `background`, where Lemnos is let
/// run behind. Only when the person asks.
#[tauri::command]
async fn open_notice_settings(app: tauri::AppHandle, background: bool) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || notices::open_settings(&app, background))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// Where macOS's Full Disk Access, Accessibility and Screen Recording stand. Never asks.
#[cfg(desktop)]
#[tauri::command]
async fn mac_access() -> Result<access::Access, AppError> {
    tauri::async_runtime::spawn_blocking(access::status)
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// Opens one of those lists in System Settings. Only when the person asks.
#[cfg(desktop)]
#[tauri::command]
async fn open_access_settings(place: access::Place) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || access::open(place))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

/// The chat now on the screen, or none; it is not told of while it can be seen.
/// Android's question whether Lemnos may be left out of battery optimisation; on a tap only.
#[tauri::command]
async fn ask_notice_exemption(app: tauri::AppHandle) -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(move || notices::ask_exemption(&app))
        .await
        .map_err(|e| AppError {
            details: Some(e.to_string()),
            ..AppError::new(ErrorCode::Internal, "Something went wrong.")
        })?
}

#[tauri::command]
fn chat_shown(chat: Option<String>) {
    notices::shown(chat);
}

/// The chat of a notice that was clicked or tapped, once.
#[tauri::command]
fn opened_by_notice() -> Option<String> {
    notices::take_tapped()
}

/// The interface has painted its first frame.
#[tauri::command]
fn ready(app: tauri::AppHandle) {
    #[cfg(desktop)]
    desktop::reveal(&app);
    // Android shows its own window.
    #[cfg(not(desktop))]
    let _ = app;
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    #[cfg(target_os = "android")]
    identity::check(identity::package_of(&data_dir), SANDBOX)?;

    notices::keep_in(&data_dir);
    let engine = Arc::new(host::engine(data_dir).map_err(|e| e.message)?);
    app.manage(Arc::clone(&engine));

    let settings = engine.settings();
    let window = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .initialization_script(theme::first_paint(settings.theme));
    #[cfg(target_os = "android")]
    let window = window.initialization_script(ANDROID_BRIDGE);
    // The page takes dropped files itself; Tauri's own handler would keep them from it.
    #[cfg(desktop)]
    let window = desktop::window(app.handle(), window, &settings).disable_drag_drop_handler();
    let window = window.build()?;
    #[cfg(desktop)]
    desktop::built(&window);
    #[cfg(not(desktop))]
    let _ = window;

    // The listeners must not call back into the engine or the link, so they only wake a thread:
    // with what the engine touched, or with nothing for news of devices.
    let (wake, changes) = mpsc::channel::<Option<Touched>>();
    #[cfg(desktop)]
    let link = {
        let host = engine_host::EngineHost::new(Arc::clone(&engine), app.asset_resolver());
        let link = host.link().map(Arc::clone);
        if let Some(link) = &link {
            let wake = wake.clone();
            // A code shown, cancelled or run out is said here and nowhere else.
            link.on_change(move || {
                let _ = wake.send(None);
            });
            #[cfg(feature = "sandbox")]
            offer_pairing_file(link, engine.data_dir());
            app.manage(Arc::clone(link));
        }
        app.manage::<Arc<dyn Host>>(Arc::new(host));
        link
    };
    #[cfg(target_os = "android")]
    app.manage(phone::android::start(app.handle(), Arc::clone(&engine)));
    engine.on_change(move |touched| {
        // Fails only once the app is quitting.
        let _ = wake.send(Some(touched));
    });
    #[cfg(desktop)]
    desktop::follow(app.handle());
    #[cfg(desktop)]
    let watch = desktop::notify::start(app.handle(), Arc::clone(&engine));
    // Last, so that whoever is to hear of it is listening. The window does not wait: a call
    // that needs a module does.
    let starting = Arc::clone(&engine);
    std::thread::spawn(move || host::start(&starting));
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        while let Ok(first) = changes.recv() {
            // One refresh covers a burst of changes: all they touched, put together.
            let (mut shown, mut held) = (Changes::default(), Changes::default());
            for heard in std::iter::once(first).chain(changes.try_iter()) {
                match heard {
                    Some(touched) => {
                        shown.merge(&touched.into());
                        held.merge(&touched.into());
                    }
                    None => shown.merge(&Changes::everything()),
                }
            }
            // The link tells companions of devices itself; only what the engine holds counts.
            #[cfg(desktop)]
            if let Some(link) = link.as_ref().filter(|_| !held.is_empty()) {
                link.changed(held);
            }
            #[cfg(not(desktop))]
            let _ = held;
            #[cfg(desktop)]
            if notices::bears_on(&shown) {
                // Fails only if the watcher has stopped, and it says why itself.
                let _ = watch.send(());
            }
            #[cfg(desktop)]
            desktop::tell(&handle, shown);
            #[cfg(not(desktop))]
            if let Err(e) = handle.emit(CHANGED, shown) {
                eprintln!("could not tell the interface about a change: {e}");
            }
            #[cfg(desktop)]
            desktop::follow(&handle);
        }
    });
    Ok(())
}

/// For testing a phone without its camera; see `pair_file`.
#[cfg(all(desktop, feature = "sandbox"))]
fn offer_pairing_file(link: &Arc<lemnos_link::Link>, data_dir: &std::path::Path) {
    let Some(path) = pair_file::wanted(data_dir) else {
        return;
    };
    let weak = Arc::downgrade(link);
    let write = move || {
        let text = weak.upgrade().and_then(|link| link.pairing_link());
        if let Err(e) = pair_file::keep(&path, text.as_deref()) {
            eprintln!("could not write the pairing file: {e}");
        }
    };
    // Removes what an earlier run may have left.
    write();
    link.on_change(write);
}

/// App entry point (desktop `main` and the Android library entry).
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    #[cfg(desktop)]
    if let Err(e) = identity::check(&context.config().identifier, SANDBOX) {
        eprintln!("fatal: {e}");
        std::process::exit(1);
    }

    // Before there is a web view, which reads these once.
    #[cfg(target_os = "macos")]
    typing::keep_as_typed();

    // Before the app has launched, or the click that launches it is lost.
    #[cfg(desktop)]
    desktop::notify::hear_clicks();

    #[cfg(desktop)]
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        call,
        ready,
        device,
        saved,
        pair_scan,
        pair_code,
        pair_leave,
        open_link,
        notices,
        chat_shown,
        opened_by_notice,
        open_notice_settings,
        ask_notice_exemption,
        desktop::pick::context_menu,
        desktop::pick::pick_folder,
        mac_access,
        open_access_settings
    ]);
    #[cfg(not(desktop))]
    let builder = tauri::Builder::default().invoke_handler(tauri::generate_handler![
        call,
        ready,
        device,
        saved,
        pair_scan,
        pair_code,
        pair_leave,
        open_link,
        notices,
        chat_shown,
        opened_by_notice,
        open_notice_settings,
        ask_notice_exemption
    ]);
    #[cfg(target_os = "android")]
    let builder = builder.plugin(phone::android::plugin());
    #[cfg(desktop)]
    let builder = desktop::configure(builder);

    let app = builder.setup(setup).build(context);
    match app {
        Ok(app) => app.run(|handle, event| {
            #[cfg(desktop)]
            desktop::on_run_event(handle, &event);
            #[cfg(not(desktop))]
            let _ = (handle, event);
        }),
        Err(e) => {
            eprintln!("fatal: {e}");
            std::process::exit(1);
        }
    }
}
