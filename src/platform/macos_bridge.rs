//! What the native macOS windows (SwiftUI, in `macos_ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

#[path = "macos_bridge/hotkeys.rs"]
mod hotkeys;
#[path = "macos_bridge/look_tab.rs"]
mod look_tab;
#[path = "macos_bridge/service.rs"]
mod service;
#[path = "macos_bridge/stage.rs"]
mod stage;
#[path = "macos_bridge/styles.rs"]
mod styles;

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

use hotkeys::keep_chosen;
use service::{KEY, TEST};
use stage::{COMMANDS_CHOSEN, FILLERS_CHOSEN};

use super::{Access, Need, Recording};
use crate::cloud::{Service, Target};
use crate::keys::{Bind, Hotkey};
use crate::langs::{self, Model};
use crate::settings::{self, NEWS, Settings};
use crate::text::ask;
use crate::{audio, controller, hear, models, words};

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

struct Hearing {
    /// The language being listened to, and the name it's for.
    now: Option<(String, String)>,
    result: Option<Result<String, String>>,
    /// The language that failed last, and why.
    problem: Option<(String, String)>,
}

static HEARING: Mutex<Hearing> = Mutex::new(Hearing { now: None, result: None, problem: None });

/// Takes what was heard, on the main thread like every other change of the settings.
fn keep_heard() {
    let (lang, name, result) = {
        let mut h = HEARING.lock().unwrap();
        let Some(result) = h.result.take() else { return };
        let Some((lang, name)) = h.now.take() else { return };
        (lang, name, result)
    };
    // A name chosen meanwhile has nothing to do with it.
    if settings::get().name.to_lowercase() != name.to_lowercase() {
        return;
    }
    match result {
        Ok(heard) => change(|s| hear::remember(&mut s.heard, &lang, &heard)),
        Err(e) => HEARING.lock().unwrap().problem = Some((lang, e)),
    }
}

/// Whether this run is the first after an update, until the user has looked at the news.
static FRESH: AtomicBool = AtomicBool::new(false);

pub fn updated() {
    FRESH.store(true, Relaxed);
}

/// So that the settings window reads the snippets again, which it otherwise keeps as typed.
static ADDED: AtomicU64 = AtomicU64::new(0);

fn access(a: Access) -> &'static str {
    match a {
        Access::Granted => "granted",
        Access::NotAsked => "notAsked",
        Access::Denied => "denied",
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_state() -> *mut c_char {
    keep_heard();
    keep_chosen();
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
                "{{\"index\":{i},\"keyName\":{},\"custom\":{},\"lang\":{},\"langName\":{},\"status\":\"{st}\",\"progress\":{progress:.3},\"error\":{},\"mb\":{}}}",
                js(&b.key.name()),
                Hotkey::first(i).is_some_and(|first| first != b.key),
                js(&b.lang),
                js(langs::name(&b.lang).unwrap_or("?")),
                js(&error),
                m.map_or(0, |m| m.bytes / 1_000_000)
            )
        })
        .collect();
    let all_ready = s.binds.len() == wanted.len() && wanted.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()));
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    let more = state_of_new(&s);
    let keys = KEY.lock().unwrap();
    let key = &keys[s.service as usize];
    give(format!(
        "{{\"ready\":{},\"listening\":{listening},\"permitted\":{permitted},\"languagesReady\":{all_ready},\"paused\":{},\"permissions\":[{}],\"binds\":[{}],\"canAdd\":{},\"live\":{},\"words\":{},\"mic\":{},\"autostart\":{},\"lastText\":{},\"unused\":{},\"handsFree\":{},\"commands\":{},\"fillers\":{},\"undoName\":{},\"snippets\":{},\"rules\":{},\"cloud\":{},\"keySaved\":{},\"keyBusy\":{},\"keyError\":{},{more}}}",
        listening && permitted && all_ready && !s.binds.is_empty(),
        controller::paused(),
        perms.join(","),
        binds.join(","),
        s.free_key().is_some(),
        s.live,
        js(&s.words.join("\n")),
        js(s.mic.as_deref().unwrap_or("")),
        super::autostart(),
        js(&controller::last_text()),
        models::unused(&used).len(),
        s.hands_free,
        s.commands,
        s.fillers,
        js(&s.undo_key.map_or_else(String::new, |k| k.name())),
        js(&s.snippets.join("\n")),
        js(&s.rules.join("\n")),
        s.cloud,
        key.saved.map_or("null", |on| if on { "true" } else { "false" }),
        key.busy,
        js(&key.problem)
    ))
}

/// The part of the state for rewriting, the name, the news and the snippets.
fn state_of_new(s: &Settings) -> String {
    let to = Target::of(s);
    let url_error = if s.server.is_empty() || s.service != Service::Server { String::new() } else { to.url().err().unwrap_or_default() };
    let (testing, ok, error) = {
        let t = TEST.lock().unwrap();
        match (t.of.as_ref() == Some(&to), &t.result) {
            (false, _) => (false, false, String::new()),
            (true, None) => (true, false, String::new()),
            (true, Some(r)) => (false, r.is_ok(), r.clone().err().unwrap_or_default()),
        }
    };
    let letters = s.name.chars().filter(|c| c.is_alphanumeric()).count();
    let h = HEARING.lock().unwrap();
    // Only the languages one can ask in, and only once their model is there.
    let names: Vec<String> = s
        .binds
        .iter()
        .filter(|b| letters >= 3 && !ask::names(&b.lang).is_empty())
        .filter(|b| langs::models_for(&[b.lang.as_str()])[0].is_some_and(|m| models::find(m).is_some()))
        .map(|b| {
            let heard = s.heard.iter().filter_map(|e| e.split_once('=')).find(|(l, _)| l.trim() == b.lang).map_or("", |(_, n)| n);
            let problem = h.problem.as_ref().filter(|p| p.0 == b.lang).map_or("", |p| p.1.as_str());
            format!("{{\"lang\":{},\"langName\":{},\"heard\":{},\"problem\":{}}}", js(&b.lang), js(langs::name(&b.lang).unwrap_or("?")), js(heard), js(problem))
        })
        .collect();
    let (styles, keys, look) = (styles::state(s, &to), hotkeys::state(), look_tab::state(&s.look));
    format!(
        "{styles},{keys},\"look\":{look},\"service\":{},\"server\":{},\"model\":{},\"urlError\":{},\"staysHere\":{},\"testing\":{testing},\"testOk\":{ok},\"testError\":{},\"name\":{},\"nameShort\":{},\"names\":[{}],\"saying\":{},\"news\":{},\"fresh\":{},\"added\":{}",
        s.service as usize,
        js(&s.server),
        js(&s.model),
        js(&url_error),
        !s.server.is_empty() && to.stays_here(),
        js(&error),
        js(&s.name),
        !s.name.is_empty() && letters < 3,
        names.join(","),
        js(h.now.as_ref().map_or("", |n| n.0.as_str())),
        js(NEWS),
        FRESH.load(Relaxed),
        ADDED.load(Relaxed)
    )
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

fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = settings::get();
    f(&mut s);
    if let Err(e) = settings::set(s) {
        super::message(&format!("Can't save the settings: {e}"));
    }
}

/// Adds a language with the first free key.
#[unsafe(no_mangle)]
pub extern "C" fn tad_add_language(code: *const c_char) {
    let code = arg(code);
    change(|s| {
        let free = s.free_key();
        if let (Some(key), Some(_), false) = (free, langs::name(&code), s.binds.iter().any(|b| b.lang == code)) {
            s.binds.push(Bind { key, lang: code });
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_language(index: i32) {
    // The places of the others change, so what was said about a key no longer fits.
    hotkeys::forget();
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
pub extern "C" fn tad_set_name(name: *const c_char) {
    let name = arg(name);
    change(|s| {
        if s.rename(&name) {
            HEARING.lock().unwrap().problem = None;
        }
    });
}

/// Listens for the name in this language, one at a time.
#[unsafe(no_mangle)]
pub extern "C" fn tad_say_name(lang: *const c_char) {
    let lang = arg(lang);
    {
        let mut h = HEARING.lock().unwrap();
        if h.now.is_some() {
            return;
        }
        (h.now, h.problem) = (Some((lang.clone(), settings::get().name)), None);
    }
    std::thread::spawn(move || {
        let r = hear::once(&lang);
        HEARING.lock().unwrap().result = Some(r);
    });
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
pub extern "C" fn tad_news_seen() {
    FRESH.store(false, Relaxed);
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
