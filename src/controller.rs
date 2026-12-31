//! What happens when: the same on every system. The system's part is in `platform`.
//!
//! Threads: the platform's main thread sees the keys and has the windows; `controller` decides what to show;
//! `label` draws the words on screen;
//! `audio` has the microphone; `recog` recognizes speech and types the text.

use std::ops::Range;
use std::process::Child;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::audio::{self, Cmd};
use crate::cloud::Target;
use crate::keys::{self, Action, Bind, Keys};
#[cfg(not(target_os = "macos"))]
use crate::recog::{self, Job, Outcome};
use crate::label::{self, Mood};
use crate::text::{self, Typed};
use crate::undo::Undo;
use crate::{cloud, langs, platform, settings};
#[cfg(not(target_os = "macos"))]
use crate::settings_window;

/// Nothing shows before this, so ordinary shortcuts don't make it flash.
const SHOW_AFTER: Duration = Duration::from_millis(200);
const NOTICE_FOR: Duration = Duration::from_secs(5);
const PROBLEM_FOR: Duration = Duration::from_millis(2500);
/// If the release of a hidden hotkey is never seen, stop after this long.
const MAX_HOLD: Duration = Duration::from_secs(300);
/// A recording with no key held may be forgotten, but has to end.
const MAX_LOCKED: Duration = Duration::from_secs(600);
const TICK: Duration = Duration::from_millis(250);
/// This long without a key or a click, and a window may open by itself.
#[cfg(not(target_os = "macos"))]
const QUIET: Duration = Duration::from_secs(3);

enum Msg {
    Key(Action, Instant),
    /// Two taps: dictation goes on with no key held.
    Locked,
    /// The undo key is a modifier and went down.
    UndoModifier,
    Outcome(Outcome),
    /// Something to tell when nobody is dictating.
    Notice(String),
    /// The service has been asked, and the text waits for the answer.
    Rewriting(cloud::Service),
    /// That is over, with what went wrong.
    Rewritten(Option<String>),
}

static KEYS: Mutex<Keys> = Mutex::new(Keys::new(Vec::new()));
static MESSAGES: OnceLock<Sender<Msg>> = OnceLock::new();
static UNDO: Mutex<Undo> = Mutex::new(Undo::new());
static LAST_TEXT: Mutex<String> = Mutex::new(String::new());
/// Counts the user's keys and clicks, to see when they pause.
static INPUTS: AtomicU64 = AtomicU64::new(0);
/// Held while keystrokes are sent: typing and deleting at the same time would garble the text.
static SENDING: Mutex<()> = Mutex::new(());

/// Starts the threads. The settings must be loaded.
pub fn start() {
    let (tx, rx) = channel();
    let (audio_tx, audio_rx) = channel();
    let (job_tx, job_rx) = channel();
    _ = MESSAGES.set(tx.clone());
    use_key_settings();
    label::start(platform::label);
    let jobs = job_tx.clone();
    std::thread::spawn(move || audio::run(audio_rx, jobs));
    let news = tx.clone();
    std::thread::spawn(move || {
        crate::models::update_with_app(|m| {
            let binds = settings::get().binds;
            let codes: Vec<&str> = binds.iter().map(|b| b.lang.as_str()).collect();
            let named: Vec<&str> = codes.iter().zip(langs::models_for(&codes)).filter(|(_, u)| u.is_some_and(|u| u.name == m.name)).filter_map(|(c, _)| langs::name(c)).collect();
            if !named.is_empty() {
                _ = news.send(Msg::Notice(format!("Speech model updated · {}", named.join(", "))));
            }
        })
    });
    std::thread::spawn(move || {
        recog::run(job_rx, |o| {
            if let Outcome::Text(t, lang) = &o {
                match text::finish(t, lang, platform::active_app().as_deref(), &settings::get()) {
                    Typed::Text(t) => type_text(t, lang),
                    Typed::Undo => undo(),
                    // On this thread, so that dictations are typed in the order they were said.
                    Typed::Ask { said, request, original } => rewrite(&said, &request, original, lang),
                }
            }
            _ = tx.send(Msg::Outcome(o));
        })
    });
    std::thread::spawn(move || run(rx, audio_tx));
    std::thread::spawn(move || watch_settings(job_tx));
}

fn use_key_settings() {
    let (s, mut k) = (settings::get(), KEYS.lock().unwrap());
    (k.binds, k.hands_free, k.undo_key) = (s.binds, s.hands_free, s.undo_key);
}

/// What follows a text, so that the next one doesn't stick to it.
fn spaced(mut t: String, lang: &str) -> String {
    if langs::has_spaces(lang) && !t.ends_with('\n') {
        t.push(' ');
    }
    t
}

fn type_text(t: String, lang: &str) {
    if t.is_empty() {
        return; // it was only sounds of hesitation
    }
    LAST_TEXT.lock().unwrap().clone_from(&t);
    let t = spaced(t, lang);
    let _sending = SENDING.lock().unwrap();
    send_text(&t, None, platform::focus());
}

/// Types into the window `focus`, which is in front, and remembers the text for undoing. `SENDING` must be held.
fn send_text(t: &str, original: Option<&str>, focus: Option<u64>) {
    let before = UNDO.lock().unwrap().disturbances();
    platform::type_text(t);
    let after = platform::focus();
    let mut undo = UNDO.lock().unwrap();
    if after != focus {
        undo.disturbed(); // part of the text may have gone elsewhere
    } else if undo.disturbances() == before {
        match original {
            Some(original) => undo.rewritten(t, original, focus),
            None => undo.typed(t, focus),
        }
    }
}

/// Calls the service with its key from the system. Only the user's own server may need none.
pub fn ask_cloud(to: &Target, said: &str, request: &str) -> Result<String, String> {
    let key = platform::secret(to.service.key());
    // `cloud` would refuse too, but without saying which key it means.
    if key.as_deref().is_none_or(str::is_empty) && to.service != cloud::Service::Server {
        return Err(format!("there is no {}, add one in the settings", to.service.key()));
    }
    cloud::rewrite(to, key.as_deref(), said, request)
}

/// Has the chosen service rewrite what was said, and types that, or what was said if it can't. Takes seconds, and no lock is held
/// meanwhile: keys and undoing go on.
fn rewrite(said: &str, request: &str, original: String, lang: &str) {
    // Where the user was when they asked.
    let (window, app) = (platform::focus(), platform::active_app());
    // Once, so that the label names the service that is called, even if the settings change meanwhile.
    let to = Target::of(&settings::get());
    send(Msg::Rewriting(to.service));
    let answer = ask_cloud(&to, said, request);
    let (text, original, mut why) = match answer {
        Ok(a) => (text::last(&a, app.as_deref(), &settings::get()), Some(original), None),
        Err(e) => (original, None, Some(format!("Not rewritten: {e}"))),
    };
    {
        let _sending = SENDING.lock().unwrap();
        LAST_TEXT.lock().unwrap().clone_from(&text);
        if platform::focus() != window {
            why = Some("Not typed, as you switched windows. It's kept as the last text".into());
        } else if !text.is_empty() {
            let original = original.map(|o| spaced(o, lang));
            send_text(&spaced(text, lang), original.as_deref(), window);
        }
    }
    send(Msg::Rewritten(why));
}

/// Takes back the last text, if nothing else has happened since. In place of a rewritten one comes what was said.
fn undo() {
    // Over both steps, so that nothing else is typed in between.
    let _sending = SENDING.lock().unwrap();
    let focus = platform::focus(); // before the lock, which the keyboard hook waits for
    let (n, original) = UNDO.lock().unwrap().take_back(focus);
    if n == 0 {
        return;
    }
    if !platform::backspace(n) {
        return;
    }
    let Some(original) = original else { return };
    LAST_TEXT.lock().unwrap().clone_from(&original.trim_end_matches(' ').to_string());
    if platform::focus() == focus {
        send_text(&original, None, focus);
    } else {
        send(Msg::Notice("Your words weren't typed, as you switched windows. They're kept as the last text".into()));
    }
}

/// The user clicked somewhere, so the last text can't be taken back anymore. Must be quick.
pub fn clicked() {
    INPUTS.fetch_add(1, Relaxed);
    KEYS.lock().unwrap().clicked();
    UNDO.lock().unwrap().disturbed();
}

static PAUSED: AtomicBool = AtomicBool::new(false);

/// While paused, the hotkeys are ordinary keys.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub fn set_paused(on: bool) {
    PAUSED.store(on, Relaxed);
    // No key would end it while paused.
    if on && KEYS.lock().unwrap().unlock() {
        send(Msg::Key(Action::Stop, Instant::now()));
    }
}

#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub fn paused() -> bool {
    PAUSED.load(Relaxed)
}

/// A key went down or up. Returns whether to hide that from other programs. Must be quick.
pub fn key_event(code: u32, down: bool) -> bool {
    INPUTS.fetch_add(1, Relaxed);
    // A modifier whose release wasn't seen must not turn combinations on, or keep them from working.
    if down {
        let_go_of_missed();
    }
    let mut keys = KEYS.lock().unwrap();
    if paused() && keys.held().is_none() {
        if down {
            UNDO.lock().unwrap().disturbed(); // the hotkeys too are ordinary keys now
        }
        return false;
    }
    let (was_locked, was_undoing) = (keys.locked(), keys.undo_modifier_down());
    let (mut action, mut hide) = keys.event(code, down);
    let undoing = keys.undo_modifier_down() && !was_undoing;
    // The settings are choosing a hotkey. Asked only now, as it reads a file.
    if (matches!(action, Action::Start(_) | Action::Undo) || undoing) && platform::recording_elsewhere() {
        keys.ignore();
        (action, hide) = (Action::None, false);
    }
    if keys.locked() && !was_locked {
        send(Msg::Locked);
    }
    if keys.undo_modifier_down() && !was_undoing {
        send(Msg::UndoModifier);
    }
    // A hotkey doesn't move the cursor, unless it's pressed as part of a shortcut.
    if down && (action == Action::Cancel || !keys.is_hotkey(code)) {
        UNDO.lock().unwrap().disturbed();
    }
    if action != Action::None {
        send(Msg::Key(action, Instant::now()));
    }
    hide
}

/// Lets go of the modifiers that the system says are up.
fn let_go_of_missed() {
    let gone = KEYS.lock().unwrap().missed(platform::is_down); // `key_event` below locks them again
    for code in gone {
        key_event(code, false);
    }
}

fn send(msg: Msg) {
    _ = MESSAGES.get().map(|m| m.send(msg));
}

pub fn last_text() -> String {
    LAST_TEXT.lock().unwrap().clone()
}

/// The languages and their hotkeys, for the menu.
#[cfg(not(target_os = "macos"))]
pub fn summary() -> Vec<String> {
    let lines: Vec<_> = settings::get().binds.iter().map(|b| format!("{}: hold {}", langs::name(&b.lang).unwrap_or("?"), b.key.name())).collect();
    if lines.is_empty() { vec!["No languages chosen".into()] } else { lines }
}

/// The settings or the setup window, and the panel by the tray icon: processes of their own.
static WINDOW: Mutex<Option<Child>> = Mutex::new(None);
#[cfg(not(target_os = "macos"))]
static PANEL: Mutex<Option<Child>> = Mutex::new(None);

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
fn open_window(arg: &str) {
    let mut w = WINDOW.lock().unwrap();
    if let Some(Ok(None)) = w.as_mut().map(Child::try_wait) {
        platform::show_settings_window();
        return;
    }
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(arg).spawn()) {
        Ok(child) => *w = Some(child),
        Err(e) => platform::message(&format!("Can't open the settings: {e}")),
    }
}

/// Opens the panel by the tray icon, or closes it if it's open. It's told the last text and whether dictation is paused.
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
        Err(e) => return platform::message(&format!("Can't open the panel: {e}")),
    };
    c.arg("--panel").env("HOVIRKA_LAST_TEXT", last_text());
    if paused() {
        c.env("HOVIRKA_PAUSED", "1");
    }
    match c.spawn() {
        Ok(child) => *p = Some(child),
        Err(e) => platform::message(&format!("Can't open the panel: {e}")),
    }
}

/// Closes the settings window, when the app quits.
#[cfg(unix)]
pub fn close_settings() {
    if let Some(mut w) = WINDOW.lock().unwrap().take() {
        _ = w.kill();
    }
}

/// Opens the tour or the news.
#[cfg(not(target_os = "macos"))]
pub fn open_help(arg: &str) {
    if let Err(e) = settings_window::open(arg) {
        platform::message(&e);
    }
}

/// Shows what's new, once after an update. A new user has no news. Call it before any window is opened: they keep the
/// settings as they found them.
#[cfg(not(target_os = "macos"))]
pub fn show_news(first_run: bool) {
    let seen = || {
        // If it can't be saved, the news only comes once more.
        _ = settings::set(settings::Settings { seen: settings::NEWS.into(), ..settings::get() });
    };
    if first_run {
        return seen();
    }
    if !settings::get().has_news(env!("CARGO_PKG_VERSION")) {
        return;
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

/// Picks up what the settings window changed, and models it downloaded.
fn watch_settings(jobs: Sender<Job>) {
    let state = || {
        let codes = settings::get().binds;
        let wanted = langs::models_for(&codes.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
        // A model that was updated has a newer file.
        let ready: Vec<_> = wanted.iter().map(|m| m.and_then(crate::models::changed)).collect();
        (codes, ready)
    };
    let changed = || std::fs::metadata(settings::path()).and_then(|m| m.modified()).ok();
    let (mut seen, mut had) = (changed(), state());
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let now = changed();
        if now != seen {
            seen = now;
            settings::load();
            use_key_settings();
            platform::hotkeys_changed();
        }
        let has = state();
        if has != had {
            had = has;
            _ = jobs.send(Job::Reload);
        }
    }
}

/// The language as shown beside the wave: its first part, in capitals.
pub fn tag(lang: &str) -> String {
    lang.split('-').next().unwrap_or(lang).to_uppercase()
}

/// The key held for this language, as short as it can be said.
pub fn key_tag(binds: &[Bind], lang: &str) -> String {
    let Some(b) = binds.iter().find(|b| b.lang == lang) else { return String::new() };
    let name = b.key.name();
    if b.key.with != 0 {
        return name; // all of a combination has to be said
    }
    let short = if cfg!(target_os = "macos") {
        [("Option", "⌥"), ("Command", "⌘"), ("Control", "⌃")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    } else {
        [("Alt", "Alt"), ("Ctrl", "Ctrl"), ("Menu", "Menu")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    };
    short.map_or(name, String::from)
}

/// The label on screen, and when to change it.
#[derive(Default)]
struct Label {
    /// The language being heard, and since when.
    listening: Option<(String, Instant)>,
    live: String,
    /// The parts of `live` that will be followed, not typed.
    marks: Vec<Range<usize>>,
    visible: bool,
    show_after: Duration,
    hide_at: Option<Instant>,
    /// Who is rewriting a text now.
    rewriting: Option<cloud::Service>,
    /// Why it failed, to be told once nobody is dictating.
    failed: Option<String>,
}

impl Label {
    fn show(&mut self, mood: Mood, text: &str) {
        self.visible = true;
        self.hide_at = None;
        label::show(mood, text);
    }

    fn hide(&mut self) {
        self.visible = false;
        self.hide_at = None;
        label::hide();
    }

    /// Shows what is left to show when there is nothing of the dictation anymore.
    fn rest(&mut self) {
        if self.listening.is_some() {
            return self.hide();
        }
        if let Some(why) = self.failed.take() {
            label::tags("", "");
            self.show(Mood::Problem, &why);
            self.hide_at = Some(Instant::now() + NOTICE_FOR);
        } else if let Some(service) = self.rewriting {
            label::tags("", "");
            self.show(Mood::Working, service.working());
        } else {
            self.hide();
        }
    }

    fn show_listening(&mut self) {
        if let Some((lang, _)) = &self.listening {
            if self.live.is_empty() {
                self.show(Mood::Listening, &format!("Listening · {}", langs::name(lang).unwrap_or("?")));
            } else {
                self.visible = true;
                self.hide_at = None;
                label::show_live(&self.live, self.marks.clone());
            }
        }
    }
}

fn run(rx: Receiver<Msg>, audio: Sender<Cmd>) {
    let mut label = Label::default();
    loop {
        let busy = label.listening.is_some() || label.hide_at.is_some();
        let msg = if busy {
            let show_in = label.listening.as_ref().filter(|_| !label.visible).map(|l| label.show_after.saturating_sub(l.1.elapsed()));
            rx.recv_timeout(show_in.unwrap_or(TICK).min(TICK))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match msg {
            Ok(Msg::Key(Action::Start(lang), at)) => {
                // A combination that grew out of the key already held takes over.
                if label.listening.is_some() {
                    _ = audio.send(Cmd::Cancel);
                }
                _ = audio.send(Cmd::Start(lang.clone(), at));
                platform::hotkey_pressed();
                label::tags(&tag(&lang), &key_tag(&settings::get().binds, &lang));
                label.listening = Some((lang, at));
                label.live.clear();
                label.visible = false; // whatever is still shown gives way to this
                // With two taps in use, a tap mustn't show anything: what's beside the wave is read only on appearing.
                label.show_after = if settings::get().hands_free { keys::TAP } else { SHOW_AFTER };
            }
            // Now, while it's down: once let go, the menu would be open and would get the Backspaces.
            Ok(Msg::UndoModifier) => platform::hotkey_pressed(),
            Ok(Msg::Locked) => {
                if let Some((lang, _)) = &label.listening {
                    label::tags(&tag(lang), &format!("{} to stop", key_tag(&settings::get().binds, lang)));
                }
            }
            Ok(Msg::Key(Action::Stop, at)) => {
                _ = audio.send(Cmd::Stop(at));
                // A locked recording ends as the key goes down, and Alt let go alone would open a menu.
                platform::hotkey_pressed();
                label.listening = None;
                // While a text is being rewritten, this one waits its turn.
                if !label.visible || label.live.is_empty() && label.rewriting.is_some() {
                    label.rest();
                } else if label.live.is_empty() {
                    label.show(Mood::Working, "Transcribing…");
                } // else leave the live text up until the final text is typed
            }
            Ok(Msg::Key(Action::Cancel, _)) => {
                _ = audio.send(Cmd::Cancel);
                label.listening = None;
                label.rest();
            }
            // Deleting takes a while, and may wait for typing; the label has to keep moving.
            Ok(Msg::Key(Action::Undo, _)) => {
                // An undo combination may have grown out of a dictation key that's being held.
                if label.listening.is_some() && !KEYS.lock().unwrap().locked() {
                    _ = audio.send(Cmd::Cancel);
                    label.listening = None;
                    label.rest();
                }
                platform::hotkey_pressed(); // the rest of a combination is still to be let go
                std::thread::spawn(undo);
            }
            Ok(Msg::Key(Action::None, _)) => {}
            Ok(Msg::Notice(t)) => {
                if label.listening.is_none() {
                    label::tags("", "");
                    label.show(Mood::Working, &t);
                    label.hide_at = Some(Instant::now() + NOTICE_FOR);
                }
            }
            Ok(Msg::Rewriting(service)) => {
                label.rewriting = Some(service);
                if label.listening.is_none() {
                    label.rest();
                }
            }
            Ok(Msg::Rewritten(why)) => {
                label.rewriting = None;
                label.failed = why;
                if label.listening.is_none() {
                    label.rest();
                }
            }
            Ok(Msg::Outcome(Outcome::Live(t))) => {
                // Here, once for each new text: the keys mustn't wait for it. Without a language, it isn't shown.
                if let Some((lang, _)) = &label.listening {
                    label.marks = text::commands_in(&t, lang, &settings::get());
                }
                label.live = t;
                if label.visible {
                    label.show_listening();
                }
            }
            Ok(Msg::Outcome(Outcome::Problem(p))) => {
                label.show(Mood::Problem, &p);
                label.hide_at = Some(Instant::now() + PROBLEM_FOR);
            }
            Ok(Msg::Outcome(Outcome::Text(..) | Outcome::Cancelled)) => {
                if label.listening.is_none() && label.hide_at.is_none() {
                    label.rest();
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                if label.hide_at.is_some_and(|t| t <= now) {
                    label.rest();
                }
                if let Some((_, since)) = &label.listening {
                    let since = *since;
                    if !label.visible && since.elapsed() >= label.show_after {
                        label.show_listening();
                    }
                    release_if_missed(since);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// If the release wasn't seen (screen locked, or a program in front that hides its keys), don't keep recording.
fn release_if_missed(since: Instant) {
    let_go_of_missed();
    let mut keys = KEYS.lock().unwrap();
    if since.elapsed() >= MAX_LOCKED && keys.unlock() {
        return send(Msg::Key(Action::Stop, Instant::now()));
    }
    let held = keys.held();
    drop(keys); // `key_event` below locks them again
    let Some(key) = held else { return };
    // The system may not know the state of a hidden key.
    let Some(code) = key.code else { return };
    let down = if key.passes() { platform::is_down(code) } else { None };
    if !down.unwrap_or(since.elapsed() < MAX_HOLD) {
        key_event(code, false);
    }
}
