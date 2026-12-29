//! What differs between systems. Each one provides the same functions:
//!
//! - `run`: the app itself. Starts `controller`, reports keys to it, shows the tray icon, and returns on quitting.
//! - `already_running`: whether the app itself runs.
//! - `quit_running`: closes the running app and waits for it.
//! - `type_text`: types into the focused program. `is_down`: whether a hotkey is down, if the system can tell.
//! - `hotkeys_changed`: other hotkeys were chosen.
//! - `hotkey_pressed`: called at the start of a dictation, for anything the system needs then.
//! - `label`: the `label::Screen` that puts the label on screen. Called on the label's thread.
//! - `message`: a message box. `show_settings_window`: brings the settings window to the front.
//! - `autostart`, `set_autostart`: starting when the user signs in.
//! - `UI_FONTS`: font files for the settings window; without them it uses its own.
//! - `settings_dir`, `data_dir`, `locale`, `curl`: where things are.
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
/// The folder of the settings and the languages up to version 2.0, when the app was called TinyASR Dictate.
const OLD_FOLDER: &str = if cfg!(target_os = "linux") { "tinyasr-dictate" } else { "TinyASR Dictate" };

/// Moves the settings and the languages of a version from before the new name, once, before anything reads them.
pub fn take_over() {
    #[cfg(unix)]
    single::quit(&data_dir().with_file_name(OLD_FOLDER));
    if !already_running() {
        take_over_folder(settings_dir());
        take_over_folder(data_dir());
    }
}

fn take_over_folder(new: std::path::PathBuf) {
    let old = new.with_file_name(OLD_FOLDER);
    if old.is_dir() && !new.exists() {
        _ = std::fs::rename(old, new);
    }
}

pub const SETTINGS_TITLE: &str = "Hovirka Settings";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_over_the_old_folder_once() {
        let base = std::env::temp_dir().join(format!("hovirka-test-{}", std::process::id()));
        let (old, new) = (base.join(OLD_FOLDER), base.join("new"));
        std::fs::create_dir_all(old.join("models")).unwrap();
        std::fs::write(old.join("settings.ini"), "a").unwrap();
        take_over_folder(new.clone());
        assert!(new.join("models").is_dir() && !old.exists());
        // Never over newer settings.
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("settings.ini"), "b").unwrap();
        take_over_folder(new.clone());
        assert_eq!(std::fs::read_to_string(new.join("settings.ini")).unwrap(), "a");
        std::fs::remove_dir_all(base).unwrap();
    }
}
