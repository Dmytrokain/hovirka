//! What the native macOS windows (SwiftUI, in `ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

mod crash;
mod find;
mod hear;
mod hotkeys;
mod languages;
mod look_tab;
mod menubar;
mod mic;
mod name;
mod service;
mod slang;
mod stage;
mod state;
mod styles;
mod talks;
mod words_tab;

use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::Ordering::Relaxed;

pub use crash::tell_crash;
pub use menubar::{show_recording, show_state};
use stage::{COMMANDS_CHOSEN, FILLERS_CHOSEN};

use super::{Need, Recording};
use crate::settings::{self, Settings};
use crate::features::{self, Feature};
use crate::tr::fill;
use crate::{audio, controller, sounds, tr};

unsafe extern "C" {
    pub fn tad_ui_start();
    pub fn tad_ui_open_settings();
    pub fn tad_ui_open_setup();
    pub fn tad_ui_open_news();
    pub fn tad_ui_open_talks();
    fn tad_ui_open_crash();
    /// Reads the state again at once, not at the next half second.
    fn tad_ui_refresh();
    /// Draws the menu bar icon for the new state.
    fn tad_ui_icon();
}

/// A JSON string.
fn js(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn give(text: String) -> *mut c_char {
    CString::new(text).unwrap_or_default().into_raw()
}

fn arg(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_free(p: *mut c_char) {
    if !p.is_null() {
        drop(unsafe { CString::from_raw(p) });
    }
}

fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = settings::get();
    f(&mut s);
    if let Err(e) = settings::set(s) {
        super::message(&fill("Can't save the settings: {error}", &[("error", &e)]));
    }
}

/// A text of the windows in the language of now.
#[unsafe(no_mangle)]
pub extern "C" fn tad_tr(text: *const c_char) -> *mut c_char {
    give(tr::tr(&arg(text)).to_string())
}

/// The language of the windows: "en" or "uk", and as the system's for anything else.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_ui(code: *const c_char) {
    let ui = tr::Ui::named(&arg(code));
    change(|s| s.ui = ui);
}

/// No tip about this feature again.
#[unsafe(no_mangle)]
pub extern "C" fn tad_close_tip(id: *const c_char) {
    let id = arg(id);
    if let Some(&f) = Feature::ALL.iter().find(|f| f.id() == id) {
        change(|s| features::close_tip(s, f));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_microphones() -> *mut c_char {
    let all: Vec<String> = audio::microphones().iter().map(|(id, name)| format!("{{\"id\":{},\"name\":{}}}", js(id), js(name))).collect();
    give(format!("[{}]", all.join(",")))
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_mic(id: *const c_char) {
    let id = arg(id);
    change(|s| s.mic = (!id.is_empty()).then_some(id));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_hands_free(on: bool) {
    change(|s| s.hands_free = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_commands(on: bool) {
    COMMANDS_CHOSEN.store(true, Relaxed);
    change(|s| s.commands = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_fillers(on: bool) {
    FILLERS_CHOSEN.store(true, Relaxed);
    change(|s| s.fillers = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_greet(on: bool) {
    change(|s| s.greet = on);
}

/// One of `sounds::Set::ALL`, which is played once, to hear what was chosen.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_sounds(set: i32) {
    if let Some(&set) = usize::try_from(set).ok().and_then(|i| sounds::Set::ALL.get(i)) {
        change(|s| s.sounds = set);
        sounds::play(set, sounds::Sound::Start);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_moving(on: bool) {
    change(|s| s.moving = on);
    // The icon may be moving now.
    unsafe { tad_ui_icon() };
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_milestones(on: bool) {
    change(|s| s.milestones = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_cloud(on: bool) {
    change(|s| s.cloud = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_live(on: bool) {
    change(|s| s.live = on);
}

/// False if it couldn't be changed.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_autostart(on: bool) -> bool {
    super::set_autostart(on).map_err(|e| super::message(&fill("Can't change the startup setting: {error}", &[("error", &e)]))).is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_paused(on: bool) {
    controller::set_paused(on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_ask_permission(need: i32) {
    super::ask_permission(if need == Need::Microphone as i32 { Need::Microphone } else { Need::Accessibility });
}

/// Returns at once: the app ends when a conversation's last lines are written.
#[unsafe(no_mangle)]
pub extern "C" fn tad_quit() {
    std::thread::spawn(|| {
        super::end_talk();
        super::on_main(|_| super::single::exit());
    });
}

/// For when the system ends the app: a shutdown, or an update. Waits, so not on the main thread.
#[unsafe(no_mangle)]
pub extern "C" fn tad_quit_talk() {
    super::end_talk();
}
