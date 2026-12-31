//! Opening the app's windows from the running app. Those on Windows and Linux are processes of their own; macOS has
//! native ones in this one.

use std::process::Child;
use std::sync::Mutex;
#[cfg(not(target_os = "macos"))]
use std::{sync::atomic::Ordering::Relaxed, time::Duration};

#[cfg(not(target_os = "macos"))]
use super::{INPUTS, KEYS};
#[cfg(windows)]
use super::paused;
use super::flow::{Card, Rank};
use super::{Msg, counts, send};
#[cfg(windows)]
use super::recent;
#[cfg(not(target_os = "macos"))]
use crate::settings_window;
#[cfg(not(target_os = "macos"))]
use crate::tr::fill;
use crate::tr::tr;
use crate::{clock, platform, presence, settings};

/// This long without a key or a click, and a window may open by itself.
#[cfg(not(target_os = "macos"))]
pub(super) const QUIET: Duration = Duration::from_secs(3);

/// The settings or the setup window, and the panel by the tray icon: processes of their own.
pub(super) static WINDOW: Mutex<Option<Child>> = Mutex::new(None);

#[cfg(windows)]
pub(super) static PANEL: Mutex<Option<Child>> = Mutex::new(None);

/// Opens the settings window, or brings the open one to the front.
pub fn open_settings() {
    // macOS has native windows in this process.
    #[cfg(target_os = "macos")]
    platform::open_settings();
    #[cfg(not(target_os = "macos"))]
    open_window("--settings");
}

/// The first-run setup, in the settings' place.
#[cfg(not(target_os = "macos"))]
pub fn open_setup() {
    open_window("--setup");
}

#[cfg(not(target_os = "macos"))]
pub(super) fn open_window(arg: &str) {
    let mut w = WINDOW.lock().unwrap();
    if let Some(Ok(None)) = w.as_mut().map(Child::try_wait) {
        platform::show_settings_window();
        return;
    }
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(arg).spawn()) {
        Ok(child) => *w = Some(child),
        Err(e) => platform::message(&fill("Can't open the settings: {error}", &[("error", &e.to_string())])),
    }
}

/// Opens the panel by the tray icon, or closes it if it's open. It's told the last text, whether dictation is
/// paused, and whether the app can look for updates.
#[cfg(windows)]
pub fn toggle_panel() {
    let mut p = PANEL.lock().unwrap();
    if let Some(child) = p.as_mut() {
        if let Ok(None) = child.try_wait() {
            _ = child.kill();
            *p = None;
            return;
        }
    }
    let mut c = match std::env::current_exe() {
        Ok(e) => std::process::Command::new(e),
        Err(e) => return platform::message(&fill("Can't open the panel: {error}", &[("error", &e.to_string())])),
    };
    c.arg("--panel").env(settings_window::LAST_TEXT, crate::recent::pack(&recent()));
    if paused() {
        c.env(settings_window::PAUSED, "1");
    }
    if platform::update::available() {
        c.env(settings_window::UPDATES, "1");
    }
    match c.spawn() {
        Ok(child) => *p = Some(child),
        Err(e) => platform::message(&fill("Can't open the panel: {error}", &[("error", &e.to_string())])),
    }
}

/// Closes the settings window, when the app quits.
#[cfg(unix)]
pub fn close_settings() {
    if let Some(mut w) = WINDOW.lock().unwrap().take() {
        _ = w.kill();
    }
}

/// Shows for a moment that the app is on, and how to use it. Call it once the keys are listened to.
pub fn greet() {
    let s = settings::get();
    if s.greet {
        let title = presence::greeting(&clock::now(), counts::started_before());
        let note = presence::note(title, &s.binds.first().map_or_else(String::new, |b| b.key.shown()));
        send(Msg::Card(Card { rank: Rank::Greeting, title: tr(title).into(), note }));
    }
}

/// Shows what's new, once after an update; otherwise only that the app is on. A new user has no news. Call it before any
/// window is opened: they keep the settings as they found them.
#[cfg(not(target_os = "macos"))]
pub fn show_news(first_run: bool) {
    let seen = || {
        // If it can't be saved, the news only comes once more.
        _ = settings::set(settings::Settings { seen: settings::NEWS.into(), ..settings::get() });
    };
    if first_run {
        return seen();
    }
    if !settings::get().has_news(env!("CARGO_PKG_VERSION")) { // not translated
        return greet();
    }
    std::thread::spawn(move || {
        // Not while the user is typing or dictating: the window would take the keys from where they go.
        loop {
            let before = INPUTS.load(Relaxed);
            std::thread::sleep(QUIET);
            let keys = KEYS.lock().unwrap();
            if INPUTS.load(Relaxed) == before && keys.held().is_none() && !keys.locked() {
                break;
            }
        }
        if settings_window::open("--news").is_ok() {
            seen();
        }
    });
}
