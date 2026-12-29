//! What differs between systems. Each one provides the same functions:
//!
//! - `run`: the app itself. Starts `controller`, reports keys to it, shows the tray icon, and returns on quitting.
//! - `quit_running`: closes the running app and waits for it.
//! - `type_text`: types into the focused program. `is_down`: whether a hotkey is down, if the system can tell.
//! - `hotkeys_changed`: other hotkeys were chosen.
//! - `hotkey_pressed`: called at the start of a dictation, for anything the system needs then.
//! - `label`: the `label::Screen` that puts the label on screen. Called on the label's thread.
//! - `message`: a message box. `show_settings_window`: brings the settings window to the front.
//! - `autostart`, `set_autostart`: starting when the user signs in.
//! - `UI_FONTS`: font files for the settings window; without them it uses its own.
//! - `settings_dir`, `data_dir`, `locale`, `curl`: where things are.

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

#[cfg(unix)]
mod single;
#[cfg(unix)]
mod text;

pub const APP: &str = "TinyASR Dictate";
pub const SETTINGS_TITLE: &str = "TinyASR Dictate Settings";
