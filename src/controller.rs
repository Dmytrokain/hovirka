//! What happens when: the same on every system. The system's part is in `platform`.
//!
//! Threads: the platform's main thread sees the keys and has the windows; `controller` decides what to show;
//! `label` draws the words on screen;
//! `audio` has the microphone; `recog` recognizes speech and types the text.

mod counts;
mod flow;
mod relay;
mod shown;
#[cfg_attr(target_os = "macos", allow(dead_code))] // until its menu and its quitting are there
mod talk;
mod typing;
mod windows;

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use flow::{Card, Effect, Flow, Rank};
pub use shown::{key_tag, tag};
#[allow(unused_imports)] // the conversations' window and the Mac's menu come with their own tasks
pub use talk::{finish_talk, open_talks, quit_talk, recording_talk, talks_folder};
#[cfg(windows)]
pub use typing::last_text;
#[cfg(target_os = "linux")]
pub use typing::type_last_again;
#[cfg(not(target_os = "linux"))]
pub use typing::recent;
use typing::{type_text, undo, rewrite};
pub use windows::*;

use crate::audio::{self, Cmd};
use crate::keys::{Action, Keys};
use crate::recog::{self, Job, Outcome};
use crate::label;
use crate::presence::{self, Counts};
use crate::text::{self, Typed};
use crate::tr::{self, fill, tr};
use crate::{cloud, langs, platform, settings, sounds};

/// Nothing shows before this, so ordinary shortcuts don't make it flash.
const SHOW_AFTER: Duration = Duration::from_millis(200);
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
    /// The microphone delivers sound, or couldn't be opened.
    Heard,
    MicFailed,
    /// The audio of a dictation is complete, and later all has been done with its text.
    Ended,
    Settled,
    /// The words so far.
    Live(String),
    Problem(String),
    /// A dictation was typed, in the language with this code.
    Typed(String, String),
    /// Something to tell when nobody is dictating.
    Notice(String),
    Card(Card),
    /// The service has been asked, and the text waits for the answer.
    Rewriting(cloud::Service),
    /// That is over: what was typed then, and its language; what went wrong.
    Rewritten(Option<(String, String)>, Option<String>),
    /// Dictation was paused or resumed.
    Paused,
}

static KEYS: Mutex<Keys> = Mutex::new(Keys::new(Vec::new()));
static MESSAGES: OnceLock<Sender<Msg>> = OnceLock::new();
/// Counts the user's keys and clicks, to see when they pause.
static INPUTS: AtomicU64 = AtomicU64::new(0);

/// Starts the threads. The settings must be loaded. `first_run`: there were none yet.
pub fn start(first_run: bool) {
    let (tx, rx) = channel();
    let (audio_tx, audio_rx) = channel();
    let (job_tx, job_rx) = channel();
    _ = MESSAGES.set(tx.clone());
    use_key_settings();
    let tally = counts::Tally::start(platform::settings_dir().join("counts"), first_run); // not translated
    label::start(platform::label);
    label::still(platform::still());
    // Between the microphone and the recognition, to see what goes there.
    let (heard_tx, heard_rx) = channel();
    let relay = Arc::new(relay::Relay::default());
    std::thread::spawn(move || audio::run(audio_rx, heard_tx));
    let (to, marks, news) = (job_tx.clone(), relay.clone(), tx.clone());
    std::thread::spawn(move || marks.run(heard_rx, to, news));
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
        recog::run(job_rx, |o| match o {
            Outcome::Live(t) => _ = tx.send(Msg::Live(t)),
            Outcome::Text(t, lang) => match text::finish(&t, &lang, platform::active_app().as_deref(), &settings::get()) {
                Typed::Text(t) => type_text(t, &lang),
                Typed::Undo => undo(true),
                // On this thread, so that dictations are typed in the order they were said.
                Typed::Ask { said, request, original } => rewrite(&said, &request, original, &lang),
            },
            Outcome::Problem(p) => _ = tx.send(Msg::Problem(p)),
            Outcome::Cancelled => {
                if relay.ours() {
                    _ = tx.send(Msg::Settled);
                }
            }
        })
    });
    std::thread::spawn(move || run(rx, audio_tx, tally));
    std::thread::spawn(move || watch_settings(job_tx));
    talk::start();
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
    send(Msg::Paused);
    // No key would end it while paused.
    if on && KEYS.lock().unwrap().unlock() {
        send(Msg::Key(Action::Stop, Instant::now()));
    }
}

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
    let line = |b: &crate::keys::Bind| fill("{language}: hold {key}", &[("language", langs::name(&b.lang).map_or("?", |n| tr(n))), ("key", &b.key.shown())]);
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
    let mut words = settings::get().words;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let now = changed();
        if now != seen {
            seen = now;
            settings::load();
            use_key_settings();
            platform::hotkeys_changed();
            // The panel adds a corrected word to the settings, like any other change.
            let now = settings::get().words;
            if let Some(word) = presence::remembered(&words, &now, &typing::last_text()) {
                let title = fill("Remembered: {word}", &[("word", &word)]);
                send(Msg::Card(Card { rank: Rank::Remembered, title, note: tr("I’ll write it this way now").into() }));
            }
            words = now;
        }
        let has = state();
        if has != had {
            had = has;
            _ = jobs.send(Job::Reload);
        }
    }
}

fn run(rx: Receiver<Msg>, audio: Sender<Cmd>, mut tally: counts::Tally) {
    let mut flow = Flow::default();
    loop {
        let now = Instant::now();
        // While a key is held, or nothing is, it's also looked whether its release was missed.
        let look = flow.recording().map(|_| now + TICK);
        let msg = match flow.wake(now).into_iter().chain(look).min() {
            Some(at) => rx.recv_timeout(at.saturating_duration_since(now)),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let now = Instant::now();
        match msg {
            Ok(Msg::Key(Action::Start(lang), at)) => {
                // A combination that grew out of the key already held takes over.
                if flow.recording().is_some() {
                    _ = audio.send(Cmd::Cancel);
                }
                _ = audio.send(Cmd::Start(lang.clone(), at));
                platform::hotkey_pressed();
                label::still(platform::still()); // it may have changed
                label::tags(&tag(&lang), &key_tag(&settings::get().binds, &lang));
                flow.start(lang, at, settings::get().hands_free);
                sounds::wake(settings::get().sounds);
            }
            // Now, while it's down: once let go, the menu would be open and would get the Backspaces.
            Ok(Msg::UndoModifier) => platform::hotkey_pressed(),
            Ok(Msg::Locked) => {
                if let Some((lang, _)) = flow.recording() {
                    label::tags(&tag(lang), &fill("{key} to stop", &[("key", &key_tag(&settings::get().binds, lang))]));
                }
                flow.locked();
            }
            Ok(Msg::Key(Action::Stop, at)) => {
                _ = audio.send(Cmd::Stop(at));
                // A locked recording ends as the key goes down, and Alt let go alone would open a menu.
                platform::hotkey_pressed();
                flow.stop(at, now);
                sounds::wake(settings::get().sounds); // it may have been a long dictation
            }
            Ok(Msg::Key(Action::Cancel, _)) => {
                _ = audio.send(Cmd::Cancel);
                flow.cancel(now);
            }
            // Deleting takes a while, and may wait for typing; the label has to keep moving.
            Ok(Msg::Key(Action::Undo, _)) => {
                // An undo combination may have grown out of a dictation key that's being held.
                if flow.recording().is_some() && !KEYS.lock().unwrap().locked() {
                    _ = audio.send(Cmd::Cancel);
                    flow.cancel(now);
                }
                platform::hotkey_pressed(); // the rest of a combination is still to be let go
                std::thread::spawn(|| undo(false));
            }
            Ok(Msg::Key(Action::None, _) | Msg::Paused) => {}
            Ok(Msg::Heard) => flow.heard(),
            Ok(Msg::MicFailed) => flow.mic_failed(),
            Ok(Msg::Ended) => flow.ended(),
            Ok(Msg::Settled) => flow.settled(now),
            Ok(Msg::Live(t)) => {
                // Here, once for each new text: the keys mustn't wait for it. Without a language, it isn't shown.
                if let Some((lang, _)) = flow.recording() {
                    let marks = text::commands_in(&t, lang, &settings::get());
                    flow.words(t, marks);
                }
            }
            Ok(Msg::Problem(p)) => flow.problem(p, now),
            Ok(Msg::Typed(t, lang)) => {
                flow.typed(now);
                count(&mut flow, &mut tally, &t, &lang);
            }
            Ok(Msg::Notice(t)) => flow.notice(t, now),
            Ok(Msg::Card(card)) => flow.card(card),
            Ok(Msg::Rewriting(service)) => flow.rewriting(service, now),
            Ok(Msg::Rewritten(typed, why)) => {
                flow.rewritten(typed.is_some(), why, now);
                if let Some((t, lang)) = typed {
                    count(&mut flow, &mut tally, &t, &lang);
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((_, since)) = flow.recording() {
                    release_if_missed(since);
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        flow.tick(now);
        flow.effects().into_iter().for_each(carry_out);
        platform::show_state(flow.icon(now, paused()));
    }
}

/// Adds a typed text to what was dictated, which may deserve a card.
fn count(flow: &mut Flow, tally: &mut counts::Tally, text: &str, lang: &str) {
    let milestones = settings::get().milestones;
    let add = |c: &mut Counts| c.typed(presence::words(text, lang), milestones);
    if let Some((title, note)) = tally.change(add) {
        flow.card(Card { rank: Rank::Counted, title, note });
    }
}

fn carry_out(effect: Effect) {
    match effect {
        Effect::NoTags => label::tags("", ""),
        Effect::Show(mood, text) => label::show(mood, &text),
        Effect::Words(text, marks) => label::show_live(&text, marks),
        Effect::Done => label::done(),
        Effect::Hide => label::hide(),
        Effect::Play(sound) => sounds::play(settings::get().sounds, sound),
        Effect::Card(title, note) => {
            label::still(platform::still());
            label::hello(&title, &note);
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
