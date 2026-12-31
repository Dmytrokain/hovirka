//! What differs between systems. Each one provides the same functions:
//!
//! - `run`: the app itself. Starts `controller`, reports keys and mouse clicks to it, shows the tray icon, and
//!   returns on quitting.
//! - `quit_running`: closes the running app and waits for it.
//! - `type_text`: types into the focused program; a line break is Shift+Enter, so that a chat doesn't send the
//!   message. `backspace`: presses Backspace that many times there. Neither press reaches `controller` as the user's.
//! - `active_app`: the focused program's name. `focus`: a number for its window. None if the system can't tell.
//!   Windows also has `app_of`, the name of the program with a process id.
//! - `is_down`: whether a hotkey is down, if the system can tell.
//! - `hotkeys_changed`: other hotkeys were chosen.
//! - `hotkey_pressed`: called at the start of a dictation, for anything the system needs then.
//! - `label`: the `label::Screen` that puts the label on screen. Called on the label's thread.
//! - `message`: a message box. `show_settings_window`: brings the settings window to the front.
//! - `autostart`, `set_autostart`: starting when the user signs in.
//! - `UI_FONTS`: font files for the settings window; without them it uses its own.
//! - `settings_dir`, `data_dir`, `locale`, `curl`: where things are.
//! - `secret`, `set_secret`: a password kept by the system, by its name. None deletes it.
//! - `permissions`, `ask_permission`: what the user must allow first (macOS only; elsewhere these are below).

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg_attr(windows, path = "windows/secret.rs")]
#[cfg_attr(target_os = "macos", path = "macos_secret.rs")]
#[cfg_attr(target_os = "linux", path = "linux/secret.rs")]
mod secrets;
pub use secrets::{secret, set_secret};

#[cfg(unix)]
mod single;
mod text;

/// Something the system makes the user allow before dictation can work. Only macOS has any.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Need {
    Accessibility,
    Microphone,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Access {
    Granted,
    /// Never asked: asking shows the system's request.
    NotAsked,
    /// Refused or switched off: only System Settings can change it.
    Denied,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub struct Permission {
    pub need: Need,
    pub name: &'static str,
    pub why: &'static str,
    pub access: Access,
}

/// What the system needs allowed, and whether it is. Empty where nothing needs allowing.
#[cfg(not(target_os = "macos"))]
pub fn permissions() -> Vec<Permission> {
    Vec::new()
}

/// Shows the system's request, or the place in the system settings where it's given.
#[cfg(not(target_os = "macos"))]
pub fn ask_permission(_: Need) {}

/// What the panel by the tray icon asks of the running app.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy)]
pub enum Tell {
    Settings,
    Setup,
    Pause,
    Resume,
}

/// Only Windows has the panel.
#[cfg(not(windows))]
pub fn tell_running(_: Tell) {}

#[cfg(target_os = "macos")]
pub fn all_permitted() -> bool {
    permissions().iter().all(|p| p.access == Access::Granted)
}

pub const APP: &str = "Hovirka";
pub const SETTINGS_TITLE: &str = "Hovirka Settings";
/// Titles of their own, by which Windows finds these windows. Not just the name, which a folder's window may have too.
pub const TOUR_TITLE: &str = "Hovirka Tour";
pub const NEWS_TITLE: &str = "New in Hovirka";
