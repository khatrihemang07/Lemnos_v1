//! What the interface asks of the Mac itself: a context menu at the pointer and a folder dialog.
//! Neither reads or writes anything; a choice is only handed back to the interface.

use serde::Deserialize;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, LogicalPosition, WebviewWindow, Wry};

/// The start of a context menu item's id, told apart from the app menu's.
pub const PREFIX: &str = "context:";
/// The event that names the chosen item.
pub const CHOSEN: &str = "context-menu";
/// More than any menu of the interface holds.
const MOST: usize = 60;
const DEEPEST: usize = 3;
const LONGEST: usize = 80;

/// One item; without a label, a line.
#[derive(Debug, Deserialize)]
pub struct Entry {
    label: Option<String>,
    id: Option<u32>,
    #[serde(default)]
    enabled: bool,
    checked: Option<bool>,
    items: Option<Vec<Entry>>,
}

/// A label as a menu takes it: not too long, and `&` shown rather than read as a mnemonic.
fn label(text: &str) -> String {
    let mut shown: String = text.chars().take(LONGEST).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    shown.replace('&', "&&")
}

fn build(
    app: &AppHandle,
    entries: &[Entry],
    depth: usize,
) -> tauri::Result<Vec<Box<dyn IsMenuItem<Wry>>>> {
    let mut items: Vec<Box<dyn IsMenuItem<Wry>>> = Vec::new();
    for entry in entries.iter().take(MOST) {
        let Some(text) = entry.label.as_deref().map(label) else {
            items.push(Box::new(PredefinedMenuItem::separator(app)?));
            continue;
        };
        let id = entry
            .id
            .map_or_else(String::new, |id| format!("{PREFIX}{id}"));
        if let Some(below) = entry.items.as_deref().filter(|_| depth < DEEPEST) {
            let below = build(app, below, depth + 1)?;
            let below: Vec<&dyn IsMenuItem<Wry>> = below.iter().map(AsRef::as_ref).collect();
            items.push(Box::new(Submenu::with_items(
                app,
                text,
                entry.enabled,
                &below,
            )?));
        } else if let Some(checked) = entry.checked {
            items.push(Box::new(CheckMenuItem::with_id(
                app,
                id,
                text,
                entry.enabled,
                checked,
                None::<&str>,
            )?));
        } else {
            items.push(Box::new(MenuItem::with_id(
                app,
                id,
                text,
                entry.enabled,
                None::<&str>,
            )?));
        }
    }
    Ok(items)
}

/// Shows a menu at a point of the window; what is chosen arrives as [`CHOSEN`].
#[tauri::command]
pub async fn context_menu(
    app: AppHandle,
    window: WebviewWindow,
    items: Vec<Entry>,
    x: f64,
    y: f64,
) -> Result<(), String> {
    let built = build(&app, &items, 1).map_err(|e| e.to_string())?;
    let built: Vec<&dyn IsMenuItem<Wry>> = built.iter().map(AsRef::as_ref).collect();
    let menu = Menu::with_items(&app, &built).map_err(|e| e.to_string())?;
    window
        .popup_menu_at(&menu, LogicalPosition::new(x, y))
        .map_err(|e| e.to_string())
}

/// A folder under the home folder, written from `~`.
fn short(path: &str, home: Option<&str>) -> String {
    match home.and_then(|home| path.strip_prefix(home)) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => format!("~{rest}"),
        _ => path.to_owned(),
    }
}

/// Asks for one folder with the system's dialog. None where it was closed.
#[cfg(target_os = "macos")]
fn choose() -> Option<String> {
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};

    let main = objc2::MainThreadMarker::new()?;
    let panel = NSOpenPanel::openPanel(main);
    panel.setCanChooseDirectories(true);
    panel.setCanChooseFiles(false);
    panel.setAllowsMultipleSelection(false);
    panel.setCanCreateDirectories(true);
    if panel.runModal() != NSModalResponseOK {
        return None;
    }
    let path = panel.URL()?.path()?.to_string();
    Some(short(&path, std::env::var("HOME").ok().as_deref()))
}

#[cfg(not(target_os = "macos"))]
fn choose() -> Option<String> {
    None
}

/// The work folder of a new chat, chosen by the user.
#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let (tell, told) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tell.send(choose());
    })
    .map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || told.recv().ok().flatten())
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_under_home_is_written_from_it() {
        assert_eq!(short("/Users/sam/Code", Some("/Users/sam")), "~/Code");
        assert_eq!(short("/Users/sam", Some("/Users/sam")), "~");
        assert_eq!(short("/Users/samuel", Some("/Users/sam")), "/Users/samuel");
        assert_eq!(short("/tmp", None), "/tmp");
    }

    #[test]
    fn a_label_is_cut_and_keeps_its_ampersands() {
        assert_eq!(label("Fish & chips"), "Fish && chips");
        assert_eq!(label(&"a".repeat(200)).chars().count(), LONGEST + 1);
    }
}
