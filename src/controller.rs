//! What happens when: the same on every system. The system's part is in `platform`.
//!
//! Threads: the platform's main thread sees the keys and has the windows; `controller` decides what to show;
//! `label` draws the words on screen;
//! `audio` has the microphone; `recog` recognizes speech and types the text.

use std::process::Child;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::audio::{self, Cmd};
use crate::keys::{Action, HOTKEYS, Keys};
use crate::recog::{self, Job, Outcome};
use crate::label::{self, Mood};
use crate::{langs, platform, settings};

/// Nothing shows before this, so ordinary shortcuts don't make it flash.
const SHOW_AFTER: Duration = Duration::from_millis(200);
const PROBLEM_FOR: Duration = Duration::from_millis(2500);
/// If the release of a hidden hotkey is never seen, stop after this long.
const MAX_HOLD: Duration = Duration::from_secs(300);
const TICK: Duration = Duration::from_millis(250);

enum Msg {
    Key(Action, Instant),
    Outcome(Outcome),
}

static KEYS: Mutex<Keys> = Mutex::new(Keys::new(Vec::new()));
static MESSAGES: OnceLock<Sender<Msg>> = OnceLock::new();
static LAST_TEXT: Mutex<String> = Mutex::new(String::new());

/// Starts the threads. The settings must be loaded.
pub fn start() {
    let (tx, rx) = channel();
    let (audio_tx, audio_rx) = channel();
    let (job_tx, job_rx) = channel();
    _ = MESSAGES.set(tx.clone());
    KEYS.lock().unwrap().binds = settings::get().binds;
    label::start(platform::label);
    let jobs = job_tx.clone();
    std::thread::spawn(move || audio::run(audio_rx, jobs));
    std::thread::spawn(move || {
        recog::run(job_rx, |o| {
            if let Outcome::Text(t, lang) = &o {
                LAST_TEXT.lock().unwrap().clone_from(t);
                // A line break could send a half-finished chat message.
                platform::type_text(&(t.replace(['\n', '\r'], " ") + if langs::has_spaces(lang) { " " } else { "" }));
            }
            _ = tx.send(Msg::Outcome(o));
        })
    });
    std::thread::spawn(move || run(rx, audio_tx));
    std::thread::spawn(move || watch_settings(job_tx));
}

/// A key went down or up. Returns whether to hide that from other programs. Must be quick.
pub fn key_event(code: u32, down: bool) -> bool {
    let (action, hide) = KEYS.lock().unwrap().event(code, down);
    if action != Action::None {
        _ = MESSAGES.get().map(|m| m.send(Msg::Key(action, Instant::now())));
    }
    hide
}

pub fn last_text() -> String {
    LAST_TEXT.lock().unwrap().clone()
}

/// The languages and their hotkeys, for the menu.
pub fn summary() -> Vec<String> {
    let lines: Vec<_> = settings::get().binds.iter().map(|b| format!("{}: hold {}", langs::name(&b.lang).unwrap_or("?"), HOTKEYS[b.key].name)).collect();
    if lines.is_empty() { vec!["No languages chosen".into()] } else { lines }
}

static WINDOW: Mutex<Option<Child>> = Mutex::new(None);

/// Opens the settings window, or brings the open one to the front.
pub fn open_settings() {
    let mut w = WINDOW.lock().unwrap();
    if let Some(Ok(None)) = w.as_mut().map(Child::try_wait) {
        platform::show_settings_window();
        return;
    }
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--settings").spawn()) {
        Ok(child) => *w = Some(child),
        Err(e) => platform::message(&format!("Can't open the settings: {e}")),
    }
}

/// Closes the settings window, when the app quits.
#[cfg(unix)]
pub fn close_settings() {
    if let Some(mut w) = WINDOW.lock().unwrap().take() {
        _ = w.kill();
    }
}

/// Picks up what the settings window changed, and models it downloaded.
fn watch_settings(jobs: Sender<Job>) {
    let state = || {
        let codes = settings::get().binds;
        let wanted = langs::models_for(&codes.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
        let ready: Vec<bool> = wanted.iter().map(|m| m.is_some_and(|m| crate::models::find(m).is_some())).collect();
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
            KEYS.lock().unwrap().binds = settings::get().binds;
            platform::hotkeys_changed();
        }
        let has = state();
        if has != had {
            had = has;
            _ = jobs.send(Job::Reload);
        }
    }
}

/// The label on screen, and when to change it.
#[derive(Default)]
struct Label {
    /// The language being heard, and since when.
    listening: Option<(String, Instant)>,
    live: String,
    visible: bool,
    hide_at: Option<Instant>,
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

    fn show_listening(&mut self) {
        if let Some((lang, _)) = &self.listening {
            if self.live.is_empty() {
                self.show(Mood::Listening, &format!("Listening · {}", langs::name(lang).unwrap_or("?")));
            } else {
                self.show(Mood::Live, &self.live.clone());
            }
        }
    }
}

fn run(rx: Receiver<Msg>, audio: Sender<Cmd>) {
    let mut label = Label::default();
    loop {
        let busy = label.listening.is_some() || label.hide_at.is_some();
        let msg = if busy {
            let show_in = label.listening.as_ref().filter(|_| !label.visible).map(|l| SHOW_AFTER.saturating_sub(l.1.elapsed()));
            rx.recv_timeout(show_in.unwrap_or(TICK).min(TICK))
        } else {
            rx.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match msg {
            Ok(Msg::Key(Action::Start(lang), at)) => {
                _ = audio.send(Cmd::Start(lang.clone(), at));
                platform::hotkey_pressed();
                label.listening = Some((lang, at));
                label.live.clear();
                label.visible = false; // whatever is still shown gives way to this
            }
            Ok(Msg::Key(Action::Stop, at)) => {
                _ = audio.send(Cmd::Stop(at));
                label.listening = None;
                if !label.visible {
                    label.hide();
                } else if label.live.is_empty() {
                    label.show(Mood::Working, "Transcribing…");
                } // else leave the live text up until the final text is typed
            }
            Ok(Msg::Key(Action::Cancel, _)) => {
                _ = audio.send(Cmd::Cancel);
                label.listening = None;
                label.hide();
            }
            Ok(Msg::Key(Action::None, _)) => {}
            Ok(Msg::Outcome(Outcome::Live(t))) => {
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
                    label.hide();
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = Instant::now();
                if label.hide_at.is_some_and(|t| t <= now) {
                    label.hide();
                }
                if let Some((_, since)) = &label.listening {
                    let since = *since;
                    if !label.visible && since.elapsed() >= SHOW_AFTER {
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
    let Some(key) = KEYS.lock().unwrap().held() else { return };
    // The system may not know the state of a hidden key.
    let down = if key.modifier { platform::is_down(key.code) } else { None };
    if !down.unwrap_or(since.elapsed() < MAX_HOLD) {
        key_event(key.code, false);
    }
}
