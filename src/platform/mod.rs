//! What differs between systems. Each one provides the same functions:
//!
//! - `run`: the app itself. Starts `controller`, reports keys and mouse clicks to it, shows the tray icon, and
//!   returns on quitting.
//! - `quit_running`: closes the running app and waits for it.
//! - `type_text`: types into the focused program; a line break is Shift+Enter, so that a chat doesn't send the
//!   message. `backspace`: presses Backspace that many times there. Neither press reaches `controller` as the user's.
//! - `open_apps`: the names of the programs with windows.
//! - `active_app`: the focused program's name. `focus`: a number for its window. None if the system can't tell.
//!   Windows also has `app_of`, the name of the program with a process id.
//! - `is_down`: whether a hotkey is down, if the system can tell.
//! - `hotkeys_changed`: other hotkeys were chosen.
//! - `hotkey_pressed`: called at the start of a dictation, for anything the system needs then.
//! - `record`: for choosing a hotkey. While the `Recording` lives, at most 30 seconds, every key goes to the caller, as
//!   its code and whether it went down, and not to other programs or to dictation. Dropping it gives the keys back.
//!   `recording_elsewhere`: whether another process is recording, so that no dictation should begin (Linux only:
//!   elsewhere the keys don't reach the running app, and this is below).
//! - `show_state`: the picture of the tray or menu bar icon for what is going on (`icon::State`). Any thread may call
//!   it, often and again; it only passes the state on, and never waits.
//! - `show_recording`: whether a conversation's microphone is open, for the red dot on the icon. Called on each
//!   change, also of whether there is a conversation, which the menu shows. Never waits.
//! - `label`: the `label::Screen` that puts the label on screen. Called on the label's thread.
//! - `message`: a message box. `show_settings_window`: brings the settings window to the front.
//! - `autostart`, `set_autostart`: starting when the user signs in.
//! - `UI_FONTS`: font files for the settings window; without them it uses its own.
//! - `settings_dir`, `data_dir`, `locale`, `ui_language`, `curl`: where things are.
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
#[cfg_attr(target_os = "macos", path = "macos/secret.rs")]
#[cfg_attr(target_os = "linux", path = "linux/secret.rs")]
mod secrets;
pub use secrets::{secret, set_secret};

/// The Mac's menu bar is drawn in Swift, which doesn't know of conversations yet.
#[cfg(target_os = "macos")]
pub fn show_recording(_: bool) {}

#[cfg(unix)]
mod single;
pub mod text;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;

/// A recording ends itself after this long, so that nobody is ever left without a keyboard.
const RECORD_FOR: Duration = Duration::from_secs(30);
/// How long, once it's over, to wait for the keys still held to be let go.
const LET_GO: Duration = Duration::from_secs(2);

/// Keys are recorded while this lives: see `record`.
pub struct Recording(Arc<AtomicBool>);

impl Drop for Recording {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

/// What a recording has taken from other programs, where it's one by one (Windows and macOS).
#[cfg(not(target_os = "linux"))]
struct Recorded {
    on_key: Box<dyn FnMut(u32, bool) + Send>,
    over: Arc<AtomicBool>,
    since: std::time::Instant,
    ended: Option<std::time::Instant>,
    /// The keys whose press was hidden. Their repeats and releases are hidden too, even after the end, or they would
    /// reach other programs or start a dictation.
    taken: Vec<u32>,
}

#[cfg(not(target_os = "linux"))]
impl Recorded {
    fn new(on_key: impl FnMut(u32, bool) + Send + 'static) -> (Recorded, Recording) {
        let over = Arc::new(AtomicBool::new(false));
        let r = Recorded { on_key: Box::new(on_key), over: over.clone(), since: std::time::Instant::now(), ended: None, taken: Vec::new() };
        (r, Recording(over))
    }

    fn over(&mut self) -> bool {
        if self.ended.is_none() && (self.over.load(Relaxed) || self.since.elapsed() >= RECORD_FOR) {
            self.ended = Some(std::time::Instant::now());
        }
        self.ended.is_some()
    }

    /// Whether there is nothing left to do.
    fn finished(&mut self) -> bool {
        self.over() && (self.taken.is_empty() || self.ended.is_some_and(|t| t.elapsed() >= LET_GO))
    }

    /// A key went down or up; `before`: it was down already when recording began. Returns whether to hide that.
    fn event(&mut self, code: u32, down: bool, before: bool) -> bool {
        if self.finished() {
            return false;
        }
        let over = self.over();
        let mut hide = self.taken.contains(&code);
        if down && !hide && !over && !before {
            self.taken.push(code);
            hide = true;
        } else if !down {
            self.taken.retain(|&c| c != code);
        }
        // The release of a key held since before passes, or the system would think it's still down.
        if !over && (hide || !down) {
            (self.on_key)(code, down);
        }
        hide
    }
}

/// Elsewhere the recording window's hook hides the keys from the running app.
#[cfg(not(target_os = "linux"))]
pub fn recording_elsewhere() -> bool {
    false
}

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
    Update,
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
#[cfg(not(target_os = "macos"))]
pub const TALKS_TITLE: &str = "Hovirka Conversations";

#[cfg(all(test, not(target_os = "linux")))]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Nothing may be left down for another program, and nothing let go that it saw go down.
    #[test]
    fn a_recording_takes_whole_presses() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let told = seen.clone();
        let (mut r, recording) = Recorded::new(move |code, down| told.lock().unwrap().push((code, down)));
        // Held since before: it goes on to the program in front, which saw it go down.
        assert!(!r.event(1, true, true));
        assert!(!r.event(1, false, true));
        assert!(r.event(2, true, false));
        assert!(r.event(2, true, false));
        assert!(r.event(3, true, false));
        assert!(r.event(3, false, false));
        drop(recording);
        // What is still held stays hidden until it's up; a new key isn't taken.
        assert!(!r.finished());
        assert!(!r.event(4, true, false));
        assert!(r.event(2, true, false));
        assert!(r.event(2, false, false));
        assert!(r.finished());
        assert_eq!(*seen.lock().unwrap(), [(1, false), (2, true), (2, true), (3, true), (3, false)]);
    }
}
