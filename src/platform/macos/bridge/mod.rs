//! What the native macOS windows (SwiftUI, in `ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

mod hotkeys;
mod languages;
mod look_tab;
mod name;
mod service;
mod stage;
mod state;
mod styles;

use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use stage::{COMMANDS_CHOSEN, FILLERS_CHOSEN};

use super::{Need, Recording};
use crate::settings::{self, Settings};
use crate::{audio, controller, words};

unsafe extern "C" {
    pub fn tad_ui_start();
    pub fn tad_ui_open_settings();
    pub fn tad_ui_open_setup();
    pub fn tad_ui_open_news();
    /// Reads the state again at once, not at the next half second.
    fn tad_ui_refresh();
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

/// Whether this run is the first after an update, until the user has looked at the news.
static FRESH: AtomicBool = AtomicBool::new(false);

pub fn updated() {
    FRESH.store(true, Relaxed);
}

/// So that the settings window reads the snippets again, which it otherwise keeps as typed.
static ADDED: AtomicU64 = AtomicU64::new(0);

fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = settings::get();
    f(&mut s);
    if let Err(e) = settings::set(s) {
        super::message(&format!("Can't save the settings: {e}"));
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

/// The user's own words, one in each line.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_words(text: *const c_char) {
    let text = arg(text);
    change(|s| s.words = words::lines(&text));
}

/// One in each line, as above.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_snippets(text: *const c_char) {
    let text = arg(text);
    change(|s| s.snippets = words::lines(&text));
}

/// Adds the user's own snippet. False if it can't be one.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_snippet(phrase: *const c_char, text: *const c_char) -> bool {
    let phrase = arg(phrase).trim().to_string();
    let text = arg(text).trim().replace("\r\n", "\n").replace(['\r', '\n'], r"\n");
    if phrase.is_empty() || phrase.contains(['=', '\r', '\n']) || text.is_empty() {
        return false;
    }
    change(|s| s.snippets.extend(words::lines(&format!("{phrase} = {text}"))));
    ADDED.fetch_add(1, Relaxed);
    true
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_rules(text: *const c_char) {
    let text = arg(text);
    change(|s| s.rules = words::lines(&text));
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
    super::set_autostart(on).map_err(|e| super::message(&format!("Can't change the startup setting: {e}"))).is_ok()
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_paused(on: bool) {
    controller::set_paused(on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_news_seen() {
    FRESH.store(false, Relaxed);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_ask_permission(need: i32) {
    super::ask_permission(if need == Need::Microphone as i32 { Need::Microphone } else { Need::Accessibility });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_quit() {
    super::single::exit()
}
