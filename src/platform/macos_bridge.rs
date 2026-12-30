//! What the native macOS windows (SwiftUI, in `macos_ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use super::{Access, Need};
use crate::keys::{Bind, HOTKEYS};
use crate::langs::{self, Model};
use crate::settings::{self, Settings};
use crate::{audio, cloud, controller, models, words};

unsafe extern "C" {
    pub fn tad_ui_start();
    pub fn tad_ui_open_settings();
    pub fn tad_ui_open_setup();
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

// ---- Downloads ----

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

static DOWNLOADS: Mutex<Option<HashMap<&'static str, Arc<Download>>>> = Mutex::new(None);

enum Status {
    Ready,
    Downloading(f64),
    Failed(String),
}

/// Whether the model is there; starts downloading it if not.
fn status(m: &'static Model) -> Status {
    if models::find(m).is_some() {
        return Status::Ready;
    }
    let mut all = DOWNLOADS.lock().unwrap();
    let all = all.get_or_insert_with(HashMap::new);
    if let Some(d) = all.get(m.name) {
        match d.result.lock().unwrap().clone() {
            None => return Status::Downloading((d.bytes.load(Relaxed) as f64 / m.bytes as f64).min(1.0)),
            Some(Err(e)) => return Status::Failed(e),
            Some(Ok(())) => {} // deleted since: again
        }
    }
    let d = Arc::new(Download::default());
    all.insert(m.name, d.clone());
    std::thread::spawn(move || {
        let r = models::download(m, |n| d.bytes.store(n, Relaxed));
        *d.result.lock().unwrap() = Some(r);
    });
    Status::Downloading(0.0)
}

// ---- The Claude key ----

/// What the window knows of the key in the Keychain. The system may ask the user before it answers, so every read and
/// change is on a thread of its own, and the state has only what the last one found. Never the key itself.
struct ApiKey {
    /// Whether one is kept; None until the Keychain has answered.
    saved: Option<bool>,
    busy: bool,
    problem: String,
}

static KEY: Mutex<ApiKey> = Mutex::new(ApiKey { saved: None, busy: false, problem: String::new() });

/// Saves or removes the key, if asked, then looks whether there is one.
fn ask_store(change: Option<Option<String>>) {
    KEY.lock().unwrap().busy = true;
    std::thread::spawn(move || {
        let r = change.map_or(Ok(()), |v| crate::platform::set_secret(cloud::Service::Claude.key(), v.as_deref()));
        let saved = Some(crate::platform::secret(cloud::Service::Claude.key()).is_some());
        *KEY.lock().unwrap() = ApiKey { saved, busy: false, problem: r.err().unwrap_or_default() };
    });
}

// ---- State ----

fn access(a: Access) -> &'static str {
    match a {
        Access::Granted => "granted",
        Access::NotAsked => "notAsked",
        Access::Denied => "denied",
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_state() -> *mut c_char {
    let s = settings::get();
    let permissions = super::permissions();
    let permitted = permissions.iter().all(|p| p.access == Access::Granted);
    let listening = super::listening();
    let perms: Vec<String> = permissions
        .iter()
        .map(|p| format!("{{\"need\":{},\"name\":{},\"why\":{},\"access\":{}}}", p.need as i32, js(p.name), js(p.why), js(access(p.access))))
        .collect();
    let wanted = langs::models_for(&s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
    let binds: Vec<String> = s
        .binds
        .iter()
        .zip(&wanted)
        .enumerate()
        .map(|(i, (b, m))| {
            let (st, progress, error) = match m.map(status) {
                Some(Status::Ready) => ("ready", 1.0, String::new()),
                Some(Status::Downloading(p)) => ("downloading", p, String::new()),
                Some(Status::Failed(e)) => ("failed", 0.0, e),
                None => ("failed", 0.0, "Unknown language".into()),
            };
            format!(
                "{{\"index\":{i},\"key\":{},\"keyName\":{},\"lang\":{},\"langName\":{},\"status\":\"{st}\",\"progress\":{progress:.3},\"error\":{},\"mb\":{}}}",
                b.key,
                js(HOTKEYS[b.key].name),
                js(&b.lang),
                js(langs::name(&b.lang).unwrap_or("?")),
                js(&error),
                m.map_or(0, |m| m.bytes / 1_000_000)
            )
        })
        .collect();
    let all_ready = s.binds.len() == wanted.len() && wanted.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()));
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    let hotkeys: Vec<String> = HOTKEYS.iter().map(|h| js(h.name)).collect();
    let key = KEY.lock().unwrap();
    give(format!(
        "{{\"ready\":{},\"listening\":{listening},\"permitted\":{permitted},\"languagesReady\":{all_ready},\"paused\":{},\"permissions\":[{}],\"binds\":[{}],\"hotkeys\":[{}],\"live\":{},\"words\":{},\"mic\":{},\"autostart\":{},\"lastText\":{},\"unused\":{},\"handsFree\":{},\"commands\":{},\"fillers\":{},\"undoKey\":{},\"snippets\":{},\"rules\":{},\"cloud\":{},\"keySaved\":{},\"keyBusy\":{},\"keyError\":{}}}",
        listening && permitted && all_ready && !s.binds.is_empty(),
        controller::paused(),
        perms.join(","),
        binds.join(","),
        hotkeys.join(","),
        s.live,
        js(&s.words.join("\n")),
        js(s.mic.as_deref().unwrap_or("")),
        super::autostart(),
        js(&controller::last_text()),
        models::unused(&used).len(),
        s.hands_free,
        s.commands,
        s.fillers,
        s.undo_key.map_or(-1, |k| k as i64),
        js(&s.snippets.join("\n")),
        js(&s.rules.join("\n")),
        s.cloud,
        key.saved.map_or("null", |on| if on { "true" } else { "false" }),
        key.busy,
        js(&key.problem)
    ))
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_languages() -> *mut c_char {
    let all: Vec<String> = langs::all().iter().map(|(code, name)| format!("{{\"code\":{},\"name\":{}}}", js(code), js(name))).collect();
    give(format!("[{}]", all.join(",")))
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_microphones() -> *mut c_char {
    let all: Vec<String> = audio::microphones().iter().map(|(id, name)| format!("{{\"id\":{},\"name\":{}}}", js(id), js(name))).collect();
    give(format!("[{}]", all.join(",")))
}

// ---- Commands ----

fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = settings::get();
    f(&mut s);
    if let Err(e) = settings::set(s) {
        super::message(&format!("Can't save the settings: {e}"));
    }
}

/// One key can't mean two languages: they swap.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_key(index: i32, key: i32) {
    let (index, key) = (index as usize, key as usize);
    change(|s| {
        if index >= s.binds.len() || key >= HOTKEYS.len() || s.undo_key == Some(key) {
            return;
        }
        let old = s.binds[index].key;
        s.binds.iter_mut().filter(|b| b.key == key).for_each(|b| b.key = old);
        s.binds[index].key = key;
    });
}

/// Adds a language with the first free key.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_language(code: *const c_char) {
    let code = arg(code);
    change(|s| {
        let free = (0..HOTKEYS.len()).find(|&k| s.undo_key != Some(k) && s.binds.iter().all(|b| b.key != k));
        if let (Some(key), Some(_), false) = (free, langs::name(&code), s.binds.iter().any(|b| b.lang == code)) {
            s.binds.push(Bind { key, lang: code });
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_language(index: i32) {
    change(|s| {
        if (index as usize) < s.binds.len() {
            s.binds.remove(index as usize);
        }
    });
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
    change(|s| s.commands = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_fillers(on: bool) {
    change(|s| s.fillers = on);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_cloud(on: bool) {
    change(|s| s.cloud = on);
}

/// Looks whether there is a key, for a window that opens.
#[unsafe(no_mangle)]
pub extern "C" fn tad_read_key() {
    ask_store(None);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_save_key(key: *const c_char) {
    let key = arg(key).trim().to_string();
    if !key.is_empty() {
        ask_store(Some(Some(key)));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_key() {
    ask_store(Some(None));
}

/// -1 for none. A key that dictates can't be it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_undo_key(key: i32) {
    let key = usize::try_from(key).ok().filter(|&k| k < HOTKEYS.len());
    change(|s| {
        if key.is_none_or(|k| s.binds.iter().all(|b| b.key != k)) {
            s.undo_key = key;
        }
    });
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

/// Tries a failed download again.
#[unsafe(no_mangle)]
pub extern "C" fn tad_retry(index: i32) {
    let s = settings::get();
    let Some(b) = s.binds.get(index as usize) else { return };
    if let Some(m) = langs::models_for(&[b.lang.as_str()])[0] {
        DOWNLOADS.lock().unwrap().get_or_insert_with(HashMap::new).remove(m.name);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_delete_unused() {
    let s = settings::get();
    let wanted = langs::models_for(&s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    for m in models::unused(&used) {
        if let Err(e) = models::delete(m) {
            super::message(&format!("Can't delete a model: {e}"));
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_ask_permission(need: i32) {
    super::ask_permission(if need == Need::Microphone as i32 { Need::Microphone } else { Need::Accessibility });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_quit() {
    super::single::exit()
}
