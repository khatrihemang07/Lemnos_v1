//! What macOS lets Lemnos reach, and so every AI it runs. Reading it never makes the system
//! ask, and only the person changes it, in System Settings.

use lemnos_core::AppError;
use serde::{Deserialize, Serialize};

/// Which of the three are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Access {
    full_disk: bool,
    accessibility: bool,
    screen_recording: bool,
}

/// One of the three.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Place {
    FullDisk,
    Accessibility,
    ScreenRecording,
}

/// System Settings, Privacy & Security, at that list.
#[cfg(any(target_os = "macos", test))]
fn page(place: Place) -> String {
    let list = match place {
        Place::FullDisk => "Privacy_AllFiles",
        Place::Accessibility => "Privacy_Accessibility",
        Place::ScreenRecording => "Privacy_ScreenCapture",
    };
    format!("x-apple.systempreferences:com.apple.preference.security?{list}")
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)] // No crate Lemnos uses has this call; it takes and keeps nothing.
fn accessibility() -> bool {
    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        /// Only looks: the variant with options is the one that can ask.
        safe fn AXIsProcessTrusted() -> u8;
    }
    AXIsProcessTrusted() != 0
}

/// Where the three stand.
#[allow(clippy::unnecessary_wraps)] // Other systems answer with an error.
#[cfg(target_os = "macos")]
pub fn status() -> Result<Access, AppError> {
    Ok(Access {
        // Only Full Disk Access lets this be opened, and trying asks nothing. It is not read.
        full_disk: std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok(),
        accessibility: accessibility(),
        screen_recording: objc2_core_graphics::CGPreflightScreenCaptureAccess(),
    })
}

/// Opens that list in System Settings.
#[cfg(target_os = "macos")]
pub fn open(place: Place) -> Result<(), AppError> {
    crate::notices::open_page(&page(place))
}

/// Only macOS has these.
#[cfg(not(target_os = "macos"))]
pub fn status() -> Result<Access, AppError> {
    Err(AppError::validation("This system has no such access."))
}

/// Only macOS has these.
#[cfg(not(target_os = "macos"))]
pub fn open(_place: Place) -> Result<(), AppError> {
    Err(AppError::validation("This system has no such access."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_button_opens_its_own_list() {
        let at = "x-apple.systempreferences:com.apple.preference.security?Privacy_";
        assert_eq!(page(Place::FullDisk), format!("{at}AllFiles"));
        assert_eq!(page(Place::Accessibility), format!("{at}Accessibility"));
        assert_eq!(page(Place::ScreenRecording), format!("{at}ScreenCapture"));
    }
}
