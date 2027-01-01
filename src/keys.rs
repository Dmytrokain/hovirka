//! Hold-to-talk key logic, kept free of system calls so it can be tested.

mod table;

use std::time::{Duration, Instant};

pub use table::*;

use crate::tr::{fill, tr};

/// A press shorter than this is a tap. `audio` throws away recordings that short, so a tap alone types nothing.
pub const TAP: Duration = Duration::from_millis(300);
/// The longest pause between two taps that switch to dictating with no key held.
const BETWEEN_TAPS: Duration = Duration::from_millis(400);

/// What is held to dictate: one key, such as "Right Ctrl", or several, such as "Ctrl + Alt + Space".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    /// The kinds of modifiers held with the key, or by themselves. 0 for a key alone.
    pub with: u8,
    /// None if modifiers alone make the combination, as in "Ctrl + Win".
    pub code: Option<u32>,
}

// not translated: names of keys
/// The keys given to new languages, best first. Not Shift: Windows turns on Filter Keys when it's held.
#[cfg(not(target_os = "macos"))]
const FIRST: &[&str] = &["Right Ctrl", "Right Alt", "Menu key", "Insert", "Scroll Lock", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
#[cfg(target_os = "macos")]
const FIRST: &[&str] = &["Right Option", "Right Command", "Right Control", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];

impl Hotkey {
    /// This key by itself.
    pub const fn alone(code: u32) -> Hotkey {
        Hotkey { with: 0, code: Some(code) }
    }

    /// The nth of the keys given to new languages.
    pub fn first(n: usize) -> Option<Hotkey> {
        Hotkey::named(FIRST.get(n)?)
    }

    /// All of those keys.
    pub fn firsts() -> impl Iterator<Item = Hotkey> {
        FIRST.iter().filter_map(|n| Hotkey::named(n))
    }

    /// From its name, as `name` gives it.
    pub fn named(name: &str) -> Option<Hotkey> {
        let mut parts: Vec<&str> = name.split(" + ").collect();
        let last = parts.pop()?;
        let kind = |p: &str| KINDS.iter().find(|k| k.1 == p).map(|k| k.0);
        let with = parts.into_iter().try_fold(0, |all, p| Some(all | kind(p)?))?;
        if let Some(k) = kind(last) {
            // One kind by itself says no side.
            return (with & !k != 0).then_some(Hotkey { with: with | k, code: None });
        }
        let k = KEYS.iter().find(|k| k.name == last)?;
        (with == 0 || k.modifier == 0).then_some(Hotkey { with, code: Some(k.code) })
    }

    pub fn name(&self) -> String {
        let kinds = KINDS.iter().filter(|k| self.with & k.0 != 0).map(|k| k.1);
        kinds.chain(self.code.and_then(key).map(|k| k.name)).collect::<Vec<_>>().join(" + ")
    }

    /// Its name for the user, in the language of the windows. `name` is for the settings file.
    pub fn shown(&self) -> String {
        let kinds = KINDS.iter().filter(|k| self.with & k.0 != 0).map(|k| k.1);
        kinds.chain(self.code.and_then(key).map(|k| in_words(k.name))).collect::<Vec<_>>().join(" + ")
    }

    /// Whether only modifiers make it. They still reach other programs, so shortcuts and AltGr characters keep working.
    /// The key of any other hotkey is hidden from them, where the system allows it.
    pub fn passes(&self) -> bool {
        self.code.and_then(key).is_none_or(|k| k.modifier != 0)
    }
}

/// A key's name for the user. Only what says where a key is gets translated. The rest is as written on the key, and
/// must stay so even where the tables have the same word with another meaning, such as "Help".
fn in_words(name: &str) -> &str {
    let side = ["Left ", "Right ", "Numpad "].iter().any(|p| name.starts_with(p)); // not translated
    let word = ["Space", "Left", "Up", "Right", "Down", "Menu key", "Forward Delete"].contains(&name); // not translated
    if side || word { tr(name) } else { name }
}

/// A chosen hotkey and the code of the language it dictates in.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    pub key: Hotkey,
    pub lang: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    None,
    /// Dictate in the language with this code.
    Start(String),
    Stop,
    Cancel,
    /// Take back the last text.
    Undo,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Active,
    /// Cancelled or finished, but the key is still down.
    Dead,
    /// Dictating after two taps, with no key held.
    Locked,
}

pub struct Keys {
    pub binds: Vec<Bind>,
    /// Two quick taps dictate until the next press.
    pub hands_free: bool,
    /// Takes back the last text.
    pub undo_key: Option<Hotkey>,
    state: State,
    key: Hotkey, // held or locked, unless idle
    /// When the held key went down; None after a click, which makes it no tap.
    pressed: Option<Instant>,
    /// The last tap: which hotkey, and when it was let go.
    tapped: Option<(Hotkey, Instant)>,
    /// Whether the held key was pressed soon after a tap of it.
    second: bool,
    /// While the undo key is down: whether nothing else has been pressed with it.
    undo_down: Option<bool>,
    /// The modifiers seen going down and not yet up. A release can go unseen, see `missed`.
    mods: Vec<u32>,
    /// Whether the key of `key` is still down, so that its auto-repeat isn't taken for a new press.
    still: bool,
}

impl Keys {
    pub const fn new(binds: Vec<Bind>) -> Keys {
        Keys { binds, hands_free: false, undo_key: None, state: State::Idle, key: Hotkey::alone(0), pressed: None, tapped: None, second: false, undo_down: None, mods: Vec::new(), still: false }
    }

    /// The hotkey being held, if any.
    pub fn held(&self) -> Option<Hotkey> {
        matches!(self.state, State::Active | State::Dead).then_some(self.key)
    }

    /// Whether it is dictating with no key held, after two quick taps.
    pub fn locked(&self) -> bool {
        self.state == State::Locked
    }

    /// Whether a modifier is down that will take back the last text when let go.
    pub fn undo_modifier_down(&self) -> bool {
        self.undo_down.is_some() && self.undo_key.is_some_and(|k| k.passes())
    }

    /// Ends such a dictation without a key press. Returns whether there was one.
    pub fn unlock(&mut self) -> bool {
        let was = self.locked();
        if was {
            self.state = State::Idle;
        }
        was
    }

    /// The mouse was clicked: a key held or let go around that is no tap, and no undo (Ctrl+click).
    pub fn clicked(&mut self) {
        (self.pressed, self.tapped) = (None, None);
        if let Some(alone) = &mut self.undo_down {
            *alone = false;
        }
    }

    /// Whether pressing this key is only part of using a hotkey.
    pub fn is_hotkey(&self, code: u32) -> bool {
        let (kind, kinds) = (modifier_of(code), self.kinds());
        let part = |k: Hotkey| k.with & kind != 0 || k.code == Some(code) && (k.with == 0 || k.with == kinds);
        self.held().is_some_and(|k| k.code == Some(code)) || self.binds.iter().map(|b| b.key).chain(self.undo_key).any(part)
    }

    /// The modifiers thought to be down that `is_down` says are up: their release wasn't seen. The caller passes each
    /// one to `event` as let go.
    pub fn missed(&mut self, is_down: impl Fn(u32) -> Option<bool>) -> Vec<u32> {
        let gone: Vec<u32> = self.mods.iter().copied().filter(|&c| is_down(c) == Some(false)).collect();
        // Nobody knows when it was let go, or what was done meanwhile, so it's no undo.
        if let (false, Some(alone)) = (gone.is_empty(), &mut self.undo_down) {
            *alone = false;
        }
        gone
    }

    /// Drops what the last press began, as if it had not been a hotkey.
    pub fn ignore(&mut self) {
        (self.state, self.tapped, self.undo_down) = (State::Idle, None, None);
    }

    /// The kinds of modifiers down.
    fn kinds(&self) -> u8 {
        self.mods.iter().fold(0, |all, &c| all | modifier_of(c))
    }

    /// Whether pressing this key makes the hotkey complete. For a key alone, what else is down doesn't matter.
    fn completes(&self, hotkey: Hotkey, code: u32) -> bool {
        if hotkey.with == 0 {
            return hotkey.code == Some(code);
        }
        self.kinds() == hotkey.with && hotkey.code.map_or(modifier_of(code) & hotkey.with != 0, |c| c == code)
    }

    /// Takes a key press or release. Returns what to do, and whether to hide the event from other programs.
    pub fn event(&mut self, code: u32, down: bool) -> (Action, bool) {
        self.event_at(code, down, Instant::now())
    }

    pub fn event_at(&mut self, code: u32, down: bool, at: Instant) -> (Action, bool) {
        let kind = modifier_of(code);
        let repeat = down && self.mods.contains(&code);
        if kind != 0 {
            self.mods.retain(|&c| c != code);
            if down {
                self.mods.push(code);
            }
        }
        // Only a tap with nothing pressed since counts. The modifiers of a combination are on the way to the next one.
        let tapped = if down { self.tapped } else { None };
        if down && !tapped.is_some_and(|(key, _)| key.with & kind != 0) {
            self.tapped = None;
        }
        // Whether this lets go of a kind of modifier that the held combination needs.
        let lets_go = !down && kind & self.key.with != 0 && self.kinds() & kind == 0;
        // Modifiers alone leave nothing to hide, so a finished one is over at once.
        if lets_go && self.state == State::Dead && self.key.code.is_none() {
            self.state = State::Idle;
        }
        if let Some(done) = self.undo_event(code, down, repeat) {
            return done;
        }
        if let (true, Some(alone)) = (down, &mut self.undo_down) {
            *alone = false;
        }
        // A combination may grow out of the key already held. With nothing held, what looks like a repeat is a press
        // after a release that wasn't seen.
        let fresh = !repeat || self.state == State::Idle;
        if down && fresh && self.state != State::Locked && (self.state == State::Idle || self.key.code != Some(code)) {
            let combination = self.binds.iter().find(|b| b.key.with != 0 && self.completes(b.key, code));
            let alone = || self.binds.iter().find(|b| self.state == State::Idle && b.key == Hotkey::alone(code));
            if let Some(b) = combination.or_else(alone) {
                if self.state != State::Active || b.key != self.key {
                    let (key, lang) = (b.key, b.lang.clone());
                    (self.state, self.key, self.pressed, self.still) = (State::Active, key, Some(at), true);
                    self.second = tapped.is_some_and(|(tap, up)| tap == key && at.duration_since(up) <= BETWEEN_TAPS);
                    self.tapped = None;
                    return (Action::Start(lang), !key.passes());
                }
            }
        }
        if self.state == State::Idle {
            return (Action::None, false);
        }
        let hotkey = self.key;
        let hide = !hotkey.passes();
        // With no key held, pressing the hotkey again ends it.
        if down && !repeat && self.state == State::Locked && !(self.still && hotkey.code == Some(code)) && self.completes(hotkey, code) {
            (self.state, self.still) = (State::Dead, true);
            return (Action::Stop, hide);
        }
        if hotkey.code == Some(code) {
            if !down {
                self.still = false;
                return match self.state {
                    State::Locked => (Action::None, hide),
                    State::Active => (self.let_go(at), hide),
                    _ => {
                        self.state = State::Idle;
                        (Action::None, hide)
                    }
                };
            }
            if self.state != State::Locked || self.still {
                return (Action::None, true); // auto-repeat
            }
        }
        if lets_go && self.state == State::Active {
            let action = self.let_go(at);
            // Its key is still down, and stays hidden until it's up.
            if self.state == State::Idle && hotkey.code.is_some() {
                self.state = State::Dead;
            }
            return (action, false);
        }
        if down && matches!(self.state, State::Active | State::Locked) {
            let undo = self.undo_key.map_or(0, |k| k.with);
            if kind & hotkey.with != 0 || self.state == State::Locked && kind & undo != 0 {
                return (Action::None, false);
            }
            // With no key held there is no release to wait for.
            self.state = if self.state == State::Active { State::Dead } else { State::Idle };
            return (Action::Cancel, false);
        }
        (Action::None, false)
    }

    /// The held hotkey was let go: stops, or after two taps goes on.
    fn let_go(&mut self, at: Instant) -> Action {
        self.state = State::Idle;
        if self.hands_free && self.pressed.is_some_and(|p| at.duration_since(p) < TAP) {
            if self.second {
                self.state = State::Locked;
                return Action::None;
            }
            self.tapped = Some((self.key, at));
        }
        Action::Stop
    }

    /// The same as `event`, if this is about the undo key.
    fn undo_event(&mut self, code: u32, down: bool, repeat: bool) -> Option<(Action, bool)> {
        let key = self.undo_key?;
        if self.binds.iter().any(|b| b.key == key) {
            return None;
        }
        let hide = !key.passes();
        let ours = key.code.map_or(modifier_of(code) & key.with != 0, |c| c == code);
        if !down {
            if !ours {
                return None;
            }
            // A modifier may be the start of a shortcut, so it only acts when let go alone.
            let alone = self.undo_down.take()?;
            return Some((if key.passes() && alone { Action::Undo } else { Action::None }, hide));
        }
        if self.undo_down.is_some() && ours && (repeat || key.code.is_some()) {
            return Some((Action::None, hide)); // auto-repeat
        }
        if repeat || !self.completes(key, code) {
            return None;
        }
        // With a dictation key held, it's a shortcut like any other. A combination may grow out of that key, though.
        if key.with == 0 && !matches!(self.state, State::Idle | State::Locked) {
            return None;
        }
        let grown = self.state == State::Active;
        if grown {
            self.state = State::Idle;
        }
        self.undo_down = Some(true);
        let action = match key.passes() {
            false => Action::Undo,
            true if grown => Action::Cancel,
            true => Action::None,
        };
        Some((action, hide))
    }
}

/// The code of Esc, which cancels choosing and so can't be chosen.
const ESC: u32 = if cfg!(windows) { 0x1B } else if cfg!(target_os = "macos") { 53 } else { 9 };

/// Collects what is pressed while the user chooses a hotkey.
#[derive(Default)]
pub struct Recorder {
    down: Vec<u32>,
    /// What is down has been given out already.
    done: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Pressed {
    /// Nothing new.
    Nothing,
    /// These are held so far, to show.
    Holding(String),
    /// The first of them was let go: these were held together, for `judge`.
    Done(Vec<u32>),
    /// Esc: the hotkey stays as it was.
    Escaped,
}

/// A hotkey that can be used, and what the user should know about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub hotkey: Hotkey,
    pub note: Option<String>,
}

impl Recorder {
    pub fn event(&mut self, code: u32, down: bool) -> Pressed {
        if down {
            if code == ESC {
                *self = Recorder::default();
                return Pressed::Escaped;
            }
            if self.down.contains(&code) {
                return Pressed::Nothing; // auto-repeat
            }
            self.down.push(code);
            self.done = false;
            return Pressed::Holding(shown(&self.down));
        }
        // Held since before, such as the Enter that started it.
        if !self.down.contains(&code) {
            return Pressed::Nothing;
        }
        let held = (!self.done).then(|| self.down.clone());
        self.done = true;
        self.down.retain(|&c| c != code);
        held.map_or(Pressed::Nothing, Pressed::Done)
    }
}

/// What is held, as it will be named: one key with its side, several without.
fn shown(held: &[u32]) -> String {
    let name = |c: &u32| key(*c).map_or("?", |k| in_words(k.name));
    if let [one] = held {
        return name(one).into();
    }
    let with = held.iter().fold(0, |all, &c| all | modifier_of(c));
    let kinds = KINDS.iter().filter(|k| with & k.0 != 0).map(|k| k.1);
    kinds.chain(held.iter().filter(|&&c| modifier_of(c) == 0).map(name)).collect::<Vec<_>>().join(" + ")
}

/// Whether the keys held together can be a hotkey. If not, why, for the user.
pub fn judge(held: &[u32]) -> Result<Choice, String> {
    let [ctrl, alt, shift, meta] = KINDS.map(|k| k.1);
    let Some(keys) = held.iter().map(|&c| key(c)).collect::<Option<Vec<_>>>() else {
        return Err(tr("Hovirka can’t use this key. Choose another one.").into());
    };
    let with = keys.iter().fold(0, |all, k| all | k.modifier);
    let rest: Vec<&Key> = keys.iter().copied().filter(|k| k.modifier == 0).collect();
    if rest.len() > 1 {
        return Err(fill("One letter or other key is enough, together with {ctrl}, {alt} or {shift}.", &[("ctrl", ctrl), ("alt", alt), ("shift", shift)]));
    }
    let hotkey = match held {
        [] => return Err(tr("Press a key.").into()),
        [one] => Hotkey::alone(*one),
        _ => Hotkey { with, code: rest.first().map(|k| k.code) },
    };
    // `text` to tell keys apart, `shown` for the messages.
    let (text, shown) = (hotkey.name(), hotkey.shown());
    if let Some(k) = rest.first() {
        // Keys that type nothing, and so can be held by themselves.
        let function = k.name.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok());
        let free = function || ["Menu key", "Insert", "Help", "Scroll Lock", "Pause", "Caps Lock"].contains(&k.name); // not translated
        if with & !SHIFT == 0 && !free {
            return Err(fill("You type with {key}. Add {ctrl}, {alt} or {meta} to it.", &[("key", &shown), ("ctrl", ctrl), ("alt", alt), ("meta", meta)]));
        }
    } else if with == SHIFT {
        return Err(fill("Holding {shift} alone turns on a mode of the system. Add another key.", &[("shift", shift)]));
    } else if held.len() > 1 && with.count_ones() == 1 {
        return Err(fill("One {key} key is enough. Hold just one, or add a different key.", &[("key", &shown)]));
    }
    let taken = match text.as_str() {
        "Ctrl + C" | "Command + C" => // not translated
            Some("{key} copies in other programs. Choose something else."),
        "Ctrl + V" | "Command + V" => // not translated
            Some("{key} pastes in other programs. Choose something else."),
        "Ctrl + X" | "Command + X" => // not translated
            Some("{key} cuts in other programs. Choose something else."),
        "Ctrl + Z" | "Command + Z" => // not translated
            Some("{key} undoes in other programs. Choose something else."),
        "Ctrl + S" | "Command + S" => // not translated
            Some("{key} saves in other programs. Choose something else."),
        "Ctrl + A" => // not translated
            Some("{key} selects everything in other programs. Choose something else."),
        "Alt + F4" => // not translated
            Some("{key} closes the window in other programs. Choose something else."),
        "Alt + Tab" | "Command + Tab" => // not translated
            Some("{key} switches programs in other programs. Choose something else."),
        "Command + Space" => // not translated
            Some("{key} opens the search in other programs. Choose something else."),
        "Win + L" | "Super + L" => // not translated
            Some("{key} locks the computer in other programs. Choose something else."),
        _ => None,
    };
    if let Some(why) = taken {
        return Err(fill(why, &[("key", &shown)]));
    }
    let letter = rest.first().is_some_and(|k| k.name.len() == 1 && k.name.chars().all(|c| c.is_ascii_alphanumeric()));
    let note = if cfg!(not(target_os = "macos")) && with == CTRL | ALT && letter {
        Some(fill("On some keyboards {key} types a letter, such as ą or €. Check it on yours.", &[("key", &shown)]))
    } else if held.len() == 1 && text.starts_with("Left ") { // not translated
        Some(tr("It works, but you use this key for shortcuts too. A right-hand one is calmer.").into())
    } else {
        None
    };
    Ok(Choice { hotkey, note })
}

#[cfg(test)]
mod tests;
