//! What the native macOS windows (SwiftUI, in `macos_ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{Access, Need};
use crate::cloud::{Service, Target};
use crate::demo::{Demo, Options, Stage};
use crate::keys::{Bind, Hotkey};
use crate::langs::{self, Model};
use crate::settings::{self, NEWS, Settings};
use crate::text::ask;
use crate::{audio, cloud, controller, hear, models, words};

unsafe extern "C" {
    pub fn tad_ui_start();
    pub fn tad_ui_open_settings();
    pub fn tad_ui_open_setup();
    pub fn tad_ui_open_news();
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

// ---- The keys of the services ----

/// What the window knows of a service's key in the Keychain. The system may ask the user before it answers, so every
/// read and change is on a thread of its own, and the state has only what the last one found. Never the key itself.
struct ApiKey {
    /// Whether one is kept; None until the Keychain has answered.
    saved: Option<bool>,
    busy: bool,
    problem: String,
}

const NO_KEY: ApiKey = ApiKey { saved: None, busy: false, problem: String::new() };

/// In the order of `Service::ALL`, so that what is found for one service is never shown for another.
static KEY: Mutex<[ApiKey; 3]> = Mutex::new([NO_KEY; 3]);

/// Saves or removes the key, if asked, then looks whether there is one.
fn ask_store(service: Service, change: Option<Option<String>>) {
    let i = service as usize;
    {
        let mut keys = KEY.lock().unwrap();
        // A look while a change is under way would lose what that one finds.
        if change.is_none() && keys[i].busy {
            return;
        }
        keys[i].busy = true;
    }
    if change.is_some() && service == Service::Server {
        forget_test();
    }
    std::thread::spawn(move || {
        let r = change.map_or(Ok(()), |v| crate::platform::set_secret(service.key(), v.as_deref()));
        let saved = Some(crate::platform::secret(service.key()).is_some());
        KEY.lock().unwrap()[i] = ApiKey { saved, busy: false, problem: r.err().unwrap_or_default() };
    });
}

// ---- Trying the user's server ----

struct Test {
    /// What was tried; None if nothing was, or it no longer counts.
    of: Option<Target>,
    result: Option<Result<(), String>>,
    /// So that a late answer to an earlier try is dropped.
    round: u64,
}

static TEST: Mutex<Test> = Mutex::new(Test { of: None, result: None, round: 0 });

fn forget_test() {
    let mut t = TEST.lock().unwrap();
    t.of = None;
    t.round += 1;
}

// ---- Learning how the name is heard ----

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
    keep_heard();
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
                place(b.key),
                js(&b.key.name()),
                js(&b.lang),
                js(langs::name(&b.lang).unwrap_or("?")),
                js(&error),
                m.map_or(0, |m| m.bytes / 1_000_000)
            )
        })
        .collect();
    let all_ready = s.binds.len() == wanted.len() && wanted.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()));
    let used: Vec<&Model> = wanted.iter().flatten().copied().collect();
    let hotkeys: Vec<String> = Hotkey::firsts().map(|h| js(&h.name())).collect();
    let more = state_of_new(&s);
    let keys = KEY.lock().unwrap();
    let key = &keys[s.service as usize];
    give(format!(
        "{{\"ready\":{},\"listening\":{listening},\"permitted\":{permitted},\"languagesReady\":{all_ready},\"paused\":{},\"permissions\":[{}],\"binds\":[{}],\"hotkeys\":[{}],\"live\":{},\"words\":{},\"mic\":{},\"autostart\":{},\"lastText\":{},\"unused\":{},\"handsFree\":{},\"commands\":{},\"fillers\":{},\"undoKey\":{},\"snippets\":{},\"rules\":{},\"cloud\":{},\"keySaved\":{},\"keyBusy\":{},\"keyError\":{},{more}}}",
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
        s.undo_key.map_or(-1, place),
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
    format!(
        "\"service\":{},\"server\":{},\"model\":{},\"urlError\":{},\"staysHere\":{},\"testing\":{testing},\"testOk\":{ok},\"testError\":{},\"name\":{},\"nameShort\":{},\"names\":[{}],\"saying\":{},\"news\":{},\"fresh\":{},\"added\":{}",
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

// ---- Commands ----

fn change(f: impl FnOnce(&mut Settings)) {
    let mut s = settings::get();
    f(&mut s);
    if let Err(e) = settings::set(s) {
        super::message(&format!("Can't save the settings: {e}"));
    }
}

/// Its place among the keys offered, or -1.
fn place(key: Hotkey) -> i64 {
    Hotkey::firsts().position(|h| h == key).map_or(-1, |i| i as i64)
}

/// One key can't mean two languages: they swap.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_key(index: i32, key: i32) {
    let (index, Some(key)) = (index as usize, usize::try_from(key).ok().and_then(Hotkey::first)) else { return };
    change(|s| {
        if index >= s.binds.len() || s.undo_key == Some(key) {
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
        let free = s.free_key();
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

/// The place in `Service::ALL`; the choice is what the window shows, so a key typed for one never goes to another.
fn service(i: i32) -> Service {
    usize::try_from(i).ok().and_then(|i| Service::ALL.get(i).copied()).unwrap_or(Service::Claude)
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_service(i: i32) {
    change(|s| s.service = service(i));
    ask_store(service(i), None);
}

/// Looks whether there is a key, for a window that opens.
#[unsafe(no_mangle)]
pub extern "C" fn tad_read_key() {
    ask_store(settings::get().service, None);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_save_key(of: i32, key: *const c_char) {
    let key = arg(key).trim().to_string();
    if !key.is_empty() {
        ask_store(service(of), Some(Some(key)));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_remove_key(of: i32) {
    ask_store(service(of), Some(None));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_server(address: *const c_char) {
    let address = arg(address).trim().to_string();
    forget_test();
    change(|s| s.server = address);
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_set_model(model: *const c_char) {
    let model = arg(model).trim().to_string();
    forget_test();
    change(|s| s.model = model);
}

/// Tries the server with the key just typed, or else the one kept. May take a minute, so on a thread of its own.
#[unsafe(no_mangle)]
pub extern "C" fn tad_test(key: *const c_char) {
    let typed = arg(key).trim().to_string();
    let to = Target::of(&settings::get());
    let round = {
        let mut t = TEST.lock().unwrap();
        t.round += 1;
        (t.of, t.result) = (Some(to.clone()), None);
        t.round
    };
    std::thread::spawn(move || {
        let key = if typed.is_empty() { crate::platform::secret(to.service.key()) } else { Some(typed) };
        let r = cloud::test(&to, key.as_deref());
        let mut t = TEST.lock().unwrap();
        if t.round == round {
            t.result = Some(r);
        }
    });
}

/// A new name forgets how the old one was heard. Its own name always works, so it counts as none.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_name(name: *const c_char) {
    let mut name = arg(name).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.to_lowercase() == "hovirka" {
        name.clear();
    }
    let old = settings::get().name;
    if name == old {
        return;
    }
    // Other capitals are heard the same.
    let renamed = name.to_lowercase() != old.to_lowercase();
    if renamed {
        HEARING.lock().unwrap().problem = None;
    }
    change(|s| {
        s.name = name;
        if renamed {
            s.heard.clear();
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

/// -1 for none. A key that dictates can't be it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_undo_key(key: i32) {
    let key = usize::try_from(key).ok().and_then(Hotkey::first);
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

// ---- The stage of the tour and of "What's new" ----

/// What each step of the tour plays, and last what the news play.
const GROUPS: [&[Demo]; 6] = [
    &[Demo::Hold],
    &[Demo::Free],
    &[Demo::Line, Demo::Um, Demo::Undo],
    &[Demo::Name, Demo::Snippet, Demo::Own],
    &[Demo::Friendlier, Demo::Shorter, Demo::English],
    &[Demo::Friendlier, Demo::Free, Demo::Line, Demo::Undo, Demo::Snippet],
];

/// In the order of `Demo`, whose place in it is what the window knows it by.
const DEMOS: [Demo; 11] = [
    Demo::Hold,
    Demo::Free,
    Demo::Line,
    Demo::Um,
    Demo::Undo,
    Demo::Name,
    Demo::Snippet,
    Demo::Own,
    Demo::Friendlier,
    Demo::Shorter,
    Demo::English,
];

/// The tour's and the news'.
static STAGES: Mutex<[Option<Stage>; 2]> = Mutex::new([None, None]);

/// Whether the user has changed these switches since the tour or the news were opened. Until then the stage plays
/// with them on, to show what they do.
static COMMANDS_CHOSEN: AtomicBool = AtomicBool::new(false);
static FILLERS_CHOSEN: AtomicBool = AtomicBool::new(false);

/// The stages' clock.
fn now() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

fn on_stage<T>(window: i32, f: impl FnOnce(&mut Stage) -> T) -> Option<T> {
    STAGES.lock().unwrap().get_mut(window as usize)?.as_mut().map(f)
}

/// `still` is for users who want less motion. `fresh` for a window that opens, not a step within it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_open(window: i32, group: i32, still: bool, fresh: bool) {
    let Some(demos) = GROUPS.get(group as usize) else { return };
    if fresh {
        COMMANDS_CHOSEN.store(false, Relaxed);
        FILLERS_CHOSEN.store(false, Relaxed);
    }
    if let Some(stage) = STAGES.lock().unwrap().get_mut(window as usize) {
        *stage = Some(Stage::new(demos, still, now()));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_play(window: i32, demo: i32) {
    if let Some(&demo) = DEMOS.get(demo as usize) {
        on_stage(window, |s| s.play(demo, now()));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_press(window: i32) {
    on_stage(window, |s| s.press(now()));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_release(window: i32) {
    on_stage(window, |s| s.release(now()));
}

/// What to draw now, as JSON. `say` and `types` are the user's own snippet, as they type it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_view(window: i32, say: *const c_char, types: *const c_char) -> *mut c_char {
    let s = settings::get();
    let commands = s.commands || !COMMANDS_CHOSEN.load(Relaxed);
    let fillers = s.fillers || !FILLERS_CHOSEN.load(Relaxed);
    let o = Options { commands, fillers, name: s.name, service: s.service, say: arg(say), types: arg(types) };
    let Some(v) = on_stage(window, |stage| stage.view(&o, now())) else { return give(String::new()) };
    let words: Vec<String> = v.words.iter().map(|w| format!("{{\"text\":{},\"look\":{}}}", js(&w.text), w.look as i32)).collect();
    give(format!(
        "{{\"demo\":{},\"typed\":{},\"words\":[{}],\"lang\":{},\"lit\":{},\"loud\":{:.2},\"hint\":{},\"moving\":{}}}",
        v.demo as i32,
        js(&v.typed),
        words.join(","),
        js(v.lang),
        v.lit,
        v.loud,
        js(v.hint),
        v.moving
    ))
}
