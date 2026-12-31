//! What the native macOS windows (SwiftUI, in `macos_ui`) ask of the app, and tell it. Plain C calls on the main thread.
//! The state goes as JSON text, which Swift decodes; every other call is a small command.

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{Access, Need, Recording};
use crate::cloud::{Service, Target};
use crate::demo::{Demo, Options, Stage};
use crate::keys::{Bind, Hotkey, Pressed, Recorder, judge};
use crate::langs::{self, Model};
use crate::look::{self, Look, Rgb};
use crate::settings::{self, NEWS, Settings, Slot};
use crate::text::{self, Typed, ask};
use crate::{audio, cloud, controller, hear, models, words};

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

// ---- Choosing a hotkey ----

/// What the window says under a hotkey.
struct Note {
    slot: Slot,
    text: String,
    /// It's a refusal, not a piece of advice.
    bad: bool,
    /// The hotkey that someone else has, which the two can swap.
    swap: Option<Hotkey>,
}

struct Choosing {
    /// The hotkey being chosen, what keeps the keys coming here, and since when.
    now: Option<(Slot, Recording, Instant)>,
    keys: Option<Recorder>,
    /// What is held so far.
    holding: String,
    /// What the keys came to, until the state is next asked for: the event tap must return fast.
    done: Option<Pressed>,
    note: Option<Note>,
}

static CHOOSING: Mutex<Choosing> = Mutex::new(Choosing { now: None, keys: None, holding: String::new(), done: None, note: None });

impl Choosing {
    /// Gives the keys back.
    fn end(&mut self) {
        (self.now, self.keys, self.done) = (None, None, None);
        self.holding.clear();
    }
}

/// Caps Lock and Fn: the event tap doesn't see them let go, so they can't be held to dictate.
const CAPS_LOCK: u32 = 57;
const FN: u32 = 63;

/// Called in the event tap for every key while one is being chosen.
fn pressed(code: u32, down: bool) {
    // Fn is held to type F1 to F12 on a laptop: the key that comes with it is the one meant.
    if code == FN {
        return;
    }
    {
        let mut c = CHOOSING.lock().unwrap();
        if c.done.is_some() {
            return;
        }
        let pressed = if down && code == CAPS_LOCK {
            // As Fn, which Hovirka has no name for, so that it says it can't use this key.
            Pressed::Done(vec![FN])
        } else {
            c.keys.get_or_insert_default().event(code, down)
        };
        match pressed {
            Pressed::Nothing => return,
            Pressed::Holding(held) => c.holding = held,
            over => c.done = Some(over),
        }
    }
    super::on_main(|_| unsafe { tad_ui_refresh() });
}

/// Takes what was pressed, on the main thread.
fn keep_chosen() {
    let (slot, hotkey, tip) = {
        let mut c = CHOOSING.lock().unwrap();
        let Some(&(slot, _, since)) = c.now.as_ref() else { return };
        // The recording has ended by itself.
        if since.elapsed() >= crate::platform::RECORD_FOR {
            c.end();
            c.note = None;
            return;
        }
        let Some(done) = c.done.take() else { return };
        let Pressed::Done(held) = done else {
            c.end();
            c.note = None;
            return;
        };
        match judge(&held) {
            // Still listening, so that another one can be pressed right away.
            Err(why) => {
                c.holding.clear();
                c.note = Some(Note { slot, text: why, bad: true, swap: None });
                return;
            }
            Ok(choice) => {
                c.end();
                (slot, choice.hotkey, choice.note)
            }
        }
    };
    offer(slot, hotkey, tip);
}

/// Gives the hotkey to this one, or if another has it, asks whether to swap.
fn offer(slot: Slot, hotkey: Hotkey, tip: Option<String>) {
    let s = settings::get();
    let note = match s.user_of(hotkey, slot) {
        Some(other) => {
            let who = match other {
                Slot::Lang(i) => s.binds.get(i).and_then(|b| langs::name(&b.lang)).unwrap_or("Another language"),
                Slot::Undo => "The undo key",
            };
            Some(Note { slot, text: format!("{who} uses {} already.", hotkey.name()), bad: true, swap: Some(hotkey) })
        }
        None => {
            change(|s| s.give(slot, hotkey));
            tip.map(|text| Note { slot, text, bad: false, swap: None })
        }
    };
    CHOOSING.lock().unwrap().note = note;
}

/// The window's number for a hotkey: a language's place, or -1 for undoing.
fn slot(i: i32) -> Slot {
    usize::try_from(i).map_or(Slot::Undo, Slot::Lang)
}

fn number(slot: Slot) -> i64 {
    match slot {
        Slot::Lang(i) => i as i64,
        Slot::Undo => -1,
    }
}

/// Starts choosing a hotkey: every key comes here until one is chosen, Esc, or `tad_record_stop`.
#[unsafe(no_mangle)]
pub extern "C" fn tad_record(i: i32) {
    {
        let mut c = CHOOSING.lock().unwrap();
        c.end();
        c.note = None;
    }
    let recording = super::record(pressed);
    let mut c = CHOOSING.lock().unwrap();
    match recording {
        Ok(r) => c.now = Some((slot(i), r, Instant::now())),
        Err(e) => c.note = Some(Note { slot: slot(i), text: e, bad: true, swap: None }),
    }
}

/// The window was closed, or the user went elsewhere.
#[unsafe(no_mangle)]
pub extern "C" fn tad_record_stop() {
    let mut c = CHOOSING.lock().unwrap();
    if c.now.is_some() {
        c.end();
        c.note = None;
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_swap_keys() {
    let note = CHOOSING.lock().unwrap().note.take();
    if let Some(Note { slot, swap: Some(hotkey), .. }) = note {
        change(|s| s.give(slot, hotkey));
    }
}

/// Back to the key a language in that place gets at first; for undoing, to none.
#[unsafe(no_mangle)]
pub extern "C" fn tad_reset_key(i: i32) {
    {
        let mut c = CHOOSING.lock().unwrap();
        c.end();
        c.note = None;
    }
    match slot(i) {
        Slot::Undo => change(|s| s.undo_key = None),
        Slot::Lang(n) => {
            if let Some(first) = Hotkey::first(n) {
                offer(Slot::Lang(n), first, None);
            }
        }
    }
}

// ---- Trying a style ----

/// What the styles are tried on.
const SAMPLE: &str = "Can’t make it tomorrow, let’s do Friday.";

struct Trial {
    /// The style that was tried, as the window sent it, and who was asked.
    name: String,
    how: String,
    to: Target,
    result: Option<Result<String, String>>,
    /// So that a late answer to an earlier try is dropped.
    round: u64,
}

static TRIAL: Mutex<Option<Trial>> = Mutex::new(None);
static ROUNDS: AtomicU64 = AtomicU64::new(0);

/// Rewrites the sample as if the style had been asked for aloud. Takes seconds.
#[unsafe(no_mangle)]
pub extern "C" fn tad_try_style(name: *const c_char, how: *const c_char) {
    let (name, how) = (arg(name), arg(how));
    let mut s = settings::get();
    let to = Target::of(&s);
    let on = s.cloud;
    // Only the sample and this style: nothing of the user's is added to what is sent.
    (s.cloud, s.commands, s.fillers) = (true, false, false);
    s.words.clear();
    s.styles = vec![format!("{name} = {how}")];
    let asked = match text::finish(&format!("{SAMPLE} Hovirka, {name}"), "en", None, &s) {
        _ if !on => Err("Switch on Rewrite with AI first.".to_string()),
        Typed::Ask { said, request, .. } => Ok((said, request)),
        _ => Err("This name can’t be asked for. Choose another one.".to_string()),
    };
    let round = ROUNDS.fetch_add(1, Relaxed) + 1;
    let result = asked.as_ref().err().map(|e| Err(e.clone()));
    *TRIAL.lock().unwrap() = Some(Trial { name, how, to: to.clone(), result, round });
    let Ok((said, request)) = asked else { return };
    std::thread::spawn(move || {
        let r = controller::ask_cloud(&to, &said, &request).map_err(|e| sentence(&e));
        if let Some(t) = TRIAL.lock().unwrap().as_mut().filter(|t| t.round == round) {
            t.result = Some(r);
        }
        super::on_main(|_| unsafe { tad_ui_refresh() });
    });
}

/// The app's messages are written to follow other words.
fn sentence(text: &str) -> String {
    let mut c = text.chars();
    c.next().map_or_else(String::new, |first| first.to_uppercase().chain(c).collect())
}

/// What is wrong with a style; empty if nothing is.
#[unsafe(no_mangle)]
pub extern "C" fn tad_style_error(name: *const c_char, how: *const c_char) -> *mut c_char {
    give(ask::style_error(&arg(name), &arg(how)).unwrap_or("").to_string())
}

/// The user's styles, "name = how" in each line.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_styles(text: *const c_char) {
    let text = arg(text);
    change(|s| s.styles = words::lines(&text));
}

// ---- The look ----

/// The colors offered besides a theme's own and one of the user's.
const SWATCHES: [(&str, Rgb); 6] = [
    ("Sky", [90, 200, 250]),
    ("Green", [111, 220, 154]),
    ("Orange", [255, 176, 102]),
    ("Pink", [255, 143, 168]),
    ("Violet", [196, 165, 255]),
    ("Yellow", [255, 214, 10]),
];

fn hex([r, g, b]: Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// What the Look tab offers, which doesn't change.
#[unsafe(no_mangle)]
pub extern "C" fn tad_looks() -> *mut c_char {
    let themes: Vec<String> = look::THEMES
        .iter()
        .map(|t| {
            format!(
                "{{\"id\":{},\"name\":{},\"back\":{},\"text\":{},\"pale\":{},\"accent\":{},\"button\":{}}}",
                js(t.id), js(t.name), js(&hex(t.back)), js(&hex(t.text)), js(&hex(t.pale)), js(&hex(t.accent)), js(&hex(t.button))
            )
        })
        .collect();
    let swatches: Vec<String> = SWATCHES.iter().map(|(name, c)| format!("{{\"name\":{},\"color\":{}}}", js(name), js(&hex(*c)))).collect();
    let places: Vec<String> = look::PLACES.iter().map(|p| js(p)).collect();
    let sizes: Vec<String> = look::SIZES.iter().map(|z| z.to_string()).collect();
    give(format!("{{\"themes\":[{}],\"swatches\":[{}],\"places\":[{}],\"sizes\":[{}]}}", themes.join(","), swatches.join(","), places.join(","), sizes.join(",")))
}

fn look_state(l: &Look) -> String {
    format!(
        "{{\"theme\":{},\"color\":{},\"accent\":{},\"button\":{},\"size\":{},\"lines\":{},\"solid\":{},\"place\":{},\"wave\":{},\"tags\":{},\"windows\":{}}}",
        l.theme,
        js(&hex(l.color.unwrap_or(l.theme().accent))),
        js(&hex(l.accent())),
        js(&hex(l.theme().button)),
        l.size,
        l.lines,
        l.solid,
        l.place,
        l.wave,
        l.tags,
        l.windows as i32
    )
}

/// One setting of the look, named and written as in the settings file.
#[unsafe(no_mangle)]
pub extern "C" fn tad_set_look(name: *const c_char, value: *const c_char) {
    let (name, value) = (arg(name), arg(value));
    change(|s| {
        s.look.read(&name, &value);
        // A theme comes with its own color.
        if name == "theme" {
            s.look.color = None;
        }
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_reset_look() {
    change(|s| s.look = Look::FIRST);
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
    let styles: Vec<String> = s
        .styles
        .iter()
        .map(|e| {
            let (name, how) = e.split_once('=').unwrap_or((e, ""));
            format!("{{\"name\":{},\"how\":{}}}", js(name.trim()), js(how.trim()))
        })
        .collect();
    let trial = TRIAL.lock().unwrap().as_ref().filter(|t| t.to == to).map_or("null".to_string(), |t| {
        let (answer, error) = match &t.result {
            Some(Ok(a)) => (a.as_str(), ""),
            Some(Err(e)) => ("", e.as_str()),
            None => ("", ""),
        };
        format!(
            "{{\"name\":{},\"how\":{},\"said\":{},\"busy\":{},\"answer\":{},\"error\":{}}}",
            js(&t.name), js(&t.how), js(SAMPLE), t.result.is_none(), js(answer), js(error)
        )
    });
    let (recording, holding, note) = {
        let c = CHOOSING.lock().unwrap();
        let note = c.note.as_ref().map_or("null".to_string(), |n| {
            format!("{{\"slot\":{},\"text\":{},\"bad\":{},\"swap\":{}}}", number(n.slot), js(&n.text), n.bad, n.swap.is_some())
        });
        (c.now.as_ref().map_or("null".to_string(), |n| number(n.0).to_string()), js(&c.holding), note)
    };
    let look = look_state(&s.look);
    format!(
        "\"styles\":[{}],\"trial\":{trial},\"recording\":{recording},\"holding\":{holding},\"note\":{note},\"look\":{look},\"service\":{},\"server\":{},\"model\":{},\"urlError\":{},\"staysHere\":{},\"testing\":{testing},\"testOk\":{ok},\"testError\":{},\"name\":{},\"nameShort\":{},\"names\":[{}],\"saying\":{},\"news\":{},\"fresh\":{},\"added\":{}",
        styles.join(","),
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
    {
        let mut c = CHOOSING.lock().unwrap();
        c.end();
        c.note = None;
    }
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
