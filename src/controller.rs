//! What happens when: the same on every system. The system's part is in `platform`.
//!
//! Threads: the platform's main thread sees the keys and has the windows; `controller` decides what to show;
//! `label` draws the words on screen;
//! `audio` has the microphone; `recog` recognizes speech and types the text.

mod shown;
mod typing;
mod windows;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use shown::{Label, NOTICE_FOR};
pub use shown::{key_tag, tag};
#[cfg(not(target_os = "linux"))]
pub use typing::last_text;
#[cfg(target_os = "linux")]
pub use typing::type_last_again;
use typing::{type_text, undo, rewrite};
pub use windows::*;

use crate::audio::{self, Cmd};
use crate::keys::{self, Action, Keys};
use crate::recog::{self, Job, Outcome};
use crate::label::{self, Mood};
use crate::text::{self, Typed};
use crate::tr::{self, fill, tr};
use crate::{cloud, langs, platform, settings};

/// Nothing shows before this, so ordinary shortcuts don't make it flash.
const SHOW_AFTER: Duration = Duration::from_millis(200);
const PROBLEM_FOR: Duration = Duration::from_millis(2500);
/// If the release of a hidden hotkey is never seen, stop after this long.
const MAX_HOLD: Duration = Duration::from_secs(300);
/// A recording with no key held may be forgotten, but has to end.
const MAX_LOCKED: Duration = Duration::from_secs(600);
const TICK: Duration = Duration::from_millis(250);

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
/// Counts the user's keys and clicks, to see when they pause.
static INPUTS: AtomicU64 = AtomicU64::new(0);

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
            let named: Vec<&str> = codes.iter().zip(langs::models_for(&codes)).filter(|(_, u)| u.is_some_and(|u| u.name == m.name)).filter_map(|(c, _)| langs::name(c)).map(|n| tr(n)).collect();
            if !named.is_empty() {
                _ = news.send(Msg::Notice(fill("Speech model updated · {languages}", &[("languages", &named.join(", "))])));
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

/// The user clicked somewhere, so the last text can't be taken back anymore. Must be quick.
pub fn clicked() {
    INPUTS.fetch_add(1, Relaxed);
    KEYS.lock().unwrap().clicked();
    typing::disturbed();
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
            typing::disturbed(); // the hotkeys too are ordinary keys now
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
        typing::disturbed();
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

/// The languages and their hotkeys, for the menu.
#[cfg(not(target_os = "macos"))]
pub fn summary() -> Vec<String> {
    let line = |b: &keys::Bind| fill("{language}: hold {key}", &[("language", langs::name(&b.lang).map_or("?", |n| tr(n))), ("key", &b.key.name())]);
    let lines: Vec<_> = settings::get().binds.iter().map(line).collect();
    if lines.is_empty() { vec![tr("No languages chosen").into()] } else { lines }
}

/// Picks up what the settings window changed, and models it downloaded.
fn watch_settings(jobs: Sender<Job>) {
    let state = || {
        let codes = settings::get().binds;
        let wanted = langs::models_for(&codes.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
        // A model that was updated has a newer file.
        let ready: Vec<_> = wanted.iter().map(|m| m.and_then(crate::models::changed)).collect();
        // Why a model failed is kept as a text, so another language of the windows means loading again.
        (codes, ready, tr::now())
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
                    label::tags(&tag(lang), &fill("{key} to stop", &[("key", &key_tag(&settings::get().binds, lang))]));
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
                    label.show(Mood::Working, tr("Transcribing…"));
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
