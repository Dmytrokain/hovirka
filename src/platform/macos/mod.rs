//! macOS: an event tap for the keys and clicks, `CGEvent` for typing, and AppKit for the label.
//! The menu bar icon, its panel, the setup and the settings are native SwiftUI windows in `ui`, which `bridge` serves.
//! Seeing the keys and typing need the Accessibility permission, which the user gives in System Settings,
//! and hearing needs the microphone's. The settings window asks for both, and opens whenever one is missing.

mod apps;
mod bridge;
mod front;
mod keys;
mod label;
mod permissions;
mod places;
mod typing;

pub use apps::open_apps;
pub use bridge::{show_recording, show_state};
use std::process::Command;
use std::sync::Once;
use std::time::Duration;

use dispatch2::DispatchQueue;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSWorkspace};

use super::{APP, Access, Need, Permission, Recorded, Recording, single};
use crate::controller;
use crate::settings::{self, NEWS};
use crate::tr::fill;

pub use front::{active_app, focus};
pub use keys::{hotkey_pressed, hotkeys_changed, is_down, listening, record};
pub use label::label;
pub use permissions::{ask_permission, permissions};
pub use places::{autostart, curl, data_dir, locale, ui_language, set_autostart, settings_dir};
pub use single::quit_running;
pub use typing::{backspace, type_text};

use keys::listen;
use permissions::trusted;

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = ("/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/SFNS.ttf");

/// Whether the user asked for less motion.
pub fn still() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

pub fn run(first_run: bool) -> Result<(), String> {
    // `--quit`: this isn't the main thread, so it can wait here.
    let quit = || {
        end_talk();
        on_main(|_| single::exit());
    };
    if !single::start(quit)? {
        return Ok(());
    }
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    label::start(mtm);
    controller::start(first_run);
    let listening = listen();
    if !listening {
        // Start listening as soon as the permission is given in System Settings.
        std::thread::spawn(|| {
            while !trusted(false) {
                std::thread::sleep(Duration::from_secs(1));
            }
            on_main(|_| _ = listen());
        });
    }
    unsafe { bridge::tad_ui_start() };
    let news = news(first_run);
    if news {
        unsafe { bridge::tad_ui_open_news() };
    }
    // The setup asks for what's missing, and gets the languages ready.
    if first_run || !(listening && super::all_permitted()) {
        unsafe { bridge::tad_ui_open_setup() };
    } else if !news {
        controller::greet();
    }
    app.run();
    Ok(())
}

/// Whether to show what's new: once after an update. A new user has seen nothing older, so is just marked as told.
fn news(first_run: bool) -> bool {
    let mut s = settings::get();
    let news = s.has_news(env!("CARGO_PKG_VERSION")); // not translated
    if !(news || first_run) {
        return false;
    }
    s.seen = NEWS.into();
    if let Err(e) = settings::set(s) {
        message(&fill("Can't save the settings: {error}", &[("error", &e)]));
    }
    news && !first_run
}

/// Before the app ends, whichever way: finishes a conversation and waits for its last lines. Only once, and whoever
/// else asks meanwhile waits too. Not for the main thread.
fn end_talk() {
    static ENDED: Once = Once::new();
    ENDED.call_once(controller::quit_talk);
}

fn on_main(f: impl FnOnce(MainThreadMarker) + Send + 'static) {
    DispatchQueue::main().exec_async(move || f(MainThreadMarker::new().unwrap()));
}

/// Such as "macOS 15.2, aarch64".
pub fn system() -> String {
    let version = Command::new("/usr/bin/sw_vers").arg("-productVersion").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()); // not translated
    format!("macOS {}, {}", version.unwrap_or_default(), std::env::consts::ARCH)
}

pub use crate::crash::named_calls as calls;

/// The window after a crash, in this process, where the app itself isn't started.
pub fn show_crash(ended: &str) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("not on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    bridge::tell_crash(ended);
    app.run();
    Ok(())
}

pub fn message(text: &str) {
    eprintln!("{APP}: {text}");
    // The text is an argument, not part of the script.
    let script = "on run a\ndisplay dialog (item 2 of a) with title (item 1 of a) buttons {\"OK\"} default button 1\nend run";
    _ = Command::new("/usr/bin/osascript").args(["-e", script, APP, text]).output();
}

/// The native settings window.
pub fn open_settings() {
    on_main(|_| unsafe { bridge::tad_ui_open_settings() });
}

/// The native window with the conversations.
pub fn open_talks() {
    on_main(|_| unsafe { bridge::tad_ui_open_talks() });
}
