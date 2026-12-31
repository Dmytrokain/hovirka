//! Hold-to-talk key logic, kept free of Windows calls so it can be tested.

use std::time::{Duration, Instant};

use crate::tr::{fill, tr};

/// A press shorter than this is a tap. `audio` throws away recordings that short, so a tap alone types nothing.
pub const TAP: Duration = Duration::from_millis(300);
/// The longest pause between two taps that switch to dictating with no key held.
const BETWEEN_TAPS: Duration = Duration::from_millis(400);

/// The kinds of modifiers, as bits. In a combination, either side counts.
pub const CTRL: u8 = 1;
pub const ALT: u8 = 2;
pub const SHIFT: u8 = 4;
/// Win, Command or Super.
pub const META: u8 = 8;

// not translated: names of keys, as in the settings file and on the keyboard
/// The kinds, in the order they are named in.
#[cfg(target_os = "macos")]
const KINDS: [(u8, &str); 4] = [(CTRL, "Control"), (ALT, "Option"), (SHIFT, "Shift"), (META, "Command")];
#[cfg(windows)]
const KINDS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Win")];
#[cfg(target_os = "linux")]
const KINDS: [(u8, &str); 4] = [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (META, "Super")];

/// A key on the keyboard.
pub struct Key {
    /// The system's code for the key: see `event`.
    pub code: u32,
    pub name: &'static str,
    /// Which kind of modifier it is; 0 if it's none.
    pub modifier: u8,
}

const fn modifier(code: u32, name: &'static str, kind: u8) -> Key {
    Key { code, name, modifier: kind }
}

const fn plain(code: u32, name: &'static str) -> Key {
    Key { code, name, modifier: 0 }
}

// not translated: names of keys
/// Virtual key codes.
#[cfg(windows)]
pub const KEYS: &[Key] = &[
    modifier(162, "Left Ctrl", CTRL), modifier(163, "Right Ctrl", CTRL),
    modifier(164, "Left Alt", ALT), modifier(165, "Right Alt", ALT),
    modifier(160, "Left Shift", SHIFT), modifier(161, "Right Shift", SHIFT),
    modifier(91, "Left Win", META), modifier(92, "Right Win", META),
    plain(65, "A"), plain(66, "B"), plain(67, "C"), plain(68, "D"), plain(69, "E"), plain(70, "F"), plain(71, "G"),
    plain(72, "H"), plain(73, "I"), plain(74, "J"), plain(75, "K"), plain(76, "L"), plain(77, "M"), plain(78, "N"),
    plain(79, "O"), plain(80, "P"), plain(81, "Q"), plain(82, "R"), plain(83, "S"), plain(84, "T"), plain(85, "U"),
    plain(86, "V"), plain(87, "W"), plain(88, "X"), plain(89, "Y"), plain(90, "Z"), plain(48, "0"), plain(49, "1"),
    plain(50, "2"), plain(51, "3"), plain(52, "4"), plain(53, "5"), plain(54, "6"), plain(55, "7"), plain(56, "8"),
    plain(57, "9"), plain(112, "F1"), plain(113, "F2"), plain(114, "F3"), plain(115, "F4"), plain(116, "F5"),
    plain(117, "F6"), plain(118, "F7"), plain(119, "F8"), plain(120, "F9"), plain(121, "F10"), plain(122, "F11"),
    plain(123, "F12"), plain(124, "F13"), plain(125, "F14"), plain(126, "F15"), plain(127, "F16"),
    plain(128, "F17"), plain(129, "F18"), plain(130, "F19"), plain(131, "F20"), plain(132, "F21"),
    plain(133, "F22"), plain(134, "F23"), plain(135, "F24"), plain(32, "Space"), plain(9, "Tab"),
    plain(13, "Enter"), plain(8, "Backspace"), plain(45, "Insert"), plain(46, "Delete"), plain(36, "Home"),
    plain(35, "End"), plain(33, "Page Up"), plain(34, "Page Down"), plain(37, "Left"), plain(38, "Up"),
    plain(39, "Right"), plain(40, "Down"), plain(20, "Caps Lock"), plain(145, "Scroll Lock"), plain(19, "Pause"),
    plain(44, "Print Screen"), plain(144, "Num Lock"), plain(93, "Menu key"), plain(96, "Numpad 0"),
    plain(97, "Numpad 1"), plain(98, "Numpad 2"), plain(99, "Numpad 3"), plain(100, "Numpad 4"),
    plain(101, "Numpad 5"), plain(102, "Numpad 6"), plain(103, "Numpad 7"), plain(104, "Numpad 8"),
    plain(105, "Numpad 9"), plain(106, "Numpad *"), plain(107, "Numpad +"), plain(109, "Numpad -"),
    plain(110, "Numpad ."), plain(111, "Numpad /"), plain(186, ";"), plain(187, "="), plain(188, ","),
    plain(189, "-"), plain(190, "."), plain(191, "/"), plain(192, "`"), plain(219, "["), plain(220, "\\"),
    plain(221, "]"), plain(222, "'"), plain(226, "<"),
];

// not translated: names of keys
/// Mac virtual key codes.
#[cfg(target_os = "macos")]
pub const KEYS: &[Key] = &[
    modifier(59, "Left Control", CTRL), modifier(62, "Right Control", CTRL),
    modifier(58, "Left Option", ALT), modifier(61, "Right Option", ALT),
    modifier(56, "Left Shift", SHIFT), modifier(60, "Right Shift", SHIFT),
    modifier(55, "Left Command", META), modifier(54, "Right Command", META),
    plain(0, "A"), plain(1, "S"), plain(2, "D"), plain(3, "F"), plain(4, "H"), plain(5, "G"), plain(6, "Z"),
    plain(7, "X"), plain(8, "C"), plain(9, "V"), plain(11, "B"), plain(12, "Q"), plain(13, "W"), plain(14, "E"),
    plain(15, "R"), plain(16, "Y"), plain(17, "T"), plain(31, "O"), plain(32, "U"), plain(34, "I"), plain(35, "P"),
    plain(37, "L"), plain(38, "J"), plain(40, "K"), plain(45, "N"), plain(46, "M"), plain(33, "["), plain(30, "]"),
    plain(39, "'"), plain(41, ";"), plain(42, "\\"), plain(43, ","), plain(44, "/"), plain(47, "."), plain(50, "`"),
    plain(24, "="), plain(27, "-"), plain(10, "§"), plain(29, "0"), plain(18, "1"), plain(19, "2"), plain(20, "3"),
    plain(21, "4"), plain(23, "5"), plain(22, "6"), plain(26, "7"), plain(28, "8"), plain(25, "9"),
    plain(122, "F1"), plain(120, "F2"), plain(99, "F3"), plain(118, "F4"), plain(96, "F5"), plain(97, "F6"),
    plain(98, "F7"), plain(100, "F8"), plain(101, "F9"), plain(109, "F10"), plain(103, "F11"), plain(111, "F12"),
    plain(105, "F13"), plain(107, "F14"), plain(113, "F15"), plain(106, "F16"), plain(64, "F17"), plain(79, "F18"),
    plain(80, "F19"), plain(90, "F20"), plain(49, "Space"), plain(48, "Tab"), plain(36, "Return"),
    plain(51, "Delete"), plain(117, "Forward Delete"), plain(115, "Home"), plain(119, "End"), plain(116, "Page Up"),
    plain(121, "Page Down"), plain(123, "Left"), plain(126, "Up"), plain(124, "Right"), plain(125, "Down"),
    plain(57, "Caps Lock"), plain(114, "Help"), plain(82, "Numpad 0"), plain(83, "Numpad 1"), plain(84, "Numpad 2"),
    plain(85, "Numpad 3"), plain(86, "Numpad 4"), plain(87, "Numpad 5"), plain(88, "Numpad 6"),
    plain(89, "Numpad 7"), plain(91, "Numpad 8"), plain(92, "Numpad 9"), plain(67, "Numpad *"),
    plain(69, "Numpad +"), plain(78, "Numpad -"), plain(65, "Numpad ."), plain(75, "Numpad /"),
    plain(76, "Numpad Enter"), plain(81, "Numpad ="),
];

// not translated: names of keys
/// X11 key codes: the kernel's, plus 8.
#[cfg(target_os = "linux")]
pub const KEYS: &[Key] = &[
    modifier(37, "Left Ctrl", CTRL), modifier(105, "Right Ctrl", CTRL),
    modifier(64, "Left Alt", ALT), modifier(108, "Right Alt", ALT),
    modifier(50, "Left Shift", SHIFT), modifier(62, "Right Shift", SHIFT),
    modifier(133, "Left Super", META), modifier(134, "Right Super", META),
    plain(24, "Q"), plain(25, "W"), plain(26, "E"), plain(27, "R"), plain(28, "T"), plain(29, "Y"), plain(30, "U"),
    plain(31, "I"), plain(32, "O"), plain(33, "P"), plain(34, "["), plain(35, "]"), plain(38, "A"), plain(39, "S"),
    plain(40, "D"), plain(41, "F"), plain(42, "G"), plain(43, "H"), plain(44, "J"), plain(45, "K"), plain(46, "L"),
    plain(47, ";"), plain(48, "'"), plain(49, "`"), plain(51, "\\"), plain(52, "Z"), plain(53, "X"), plain(54, "C"),
    plain(55, "V"), plain(56, "B"), plain(57, "N"), plain(58, "M"), plain(59, ","), plain(60, "."), plain(61, "/"),
    plain(10, "1"), plain(11, "2"), plain(12, "3"), plain(13, "4"), plain(14, "5"), plain(15, "6"), plain(16, "7"),
    plain(17, "8"), plain(18, "9"), plain(19, "0"), plain(20, "-"), plain(21, "="), plain(67, "F1"),
    plain(68, "F2"), plain(69, "F3"), plain(70, "F4"), plain(71, "F5"), plain(72, "F6"), plain(73, "F7"),
    plain(74, "F8"), plain(75, "F9"), plain(76, "F10"), plain(95, "F11"), plain(96, "F12"), plain(191, "F13"),
    plain(192, "F14"), plain(193, "F15"), plain(194, "F16"), plain(195, "F17"), plain(196, "F18"),
    plain(197, "F19"), plain(198, "F20"), plain(199, "F21"), plain(200, "F22"), plain(201, "F23"),
    plain(202, "F24"), plain(65, "Space"), plain(23, "Tab"), plain(36, "Enter"), plain(22, "Backspace"),
    plain(118, "Insert"), plain(119, "Delete"), plain(110, "Home"), plain(115, "End"), plain(112, "Page Up"),
    plain(117, "Page Down"), plain(113, "Left"), plain(111, "Up"), plain(114, "Right"), plain(116, "Down"),
    plain(66, "Caps Lock"), plain(78, "Scroll Lock"), plain(127, "Pause"), plain(107, "Print Screen"),
    plain(77, "Num Lock"), plain(135, "Menu key"), plain(94, "<"), plain(90, "Numpad 0"), plain(87, "Numpad 1"),
    plain(88, "Numpad 2"), plain(89, "Numpad 3"), plain(83, "Numpad 4"), plain(84, "Numpad 5"),
    plain(85, "Numpad 6"), plain(79, "Numpad 7"), plain(80, "Numpad 8"), plain(81, "Numpad 9"),
    plain(63, "Numpad *"), plain(86, "Numpad +"), plain(82, "Numpad -"), plain(91, "Numpad ."),
    plain(106, "Numpad /"), plain(104, "Numpad Enter"),
];

pub fn key(code: u32) -> Option<&'static Key> {
    KEYS.iter().find(|k| k.code == code)
}

/// Which kind of modifier this key is; 0 if it's none.
fn modifier_of(code: u32) -> u8 {
    key(code).map_or(0, |k| k.modifier)
}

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
mod tests {
    use super::*;

    const RIGHT_CTRL: &str = if cfg!(target_os = "macos") { "Right Control" } else { "Right Ctrl" };

    const OTHER: u32 = 0xFFFF;

    fn keys(names: &[(&str, &str)]) -> Keys {
        let bind = |(key, lang): &(&str, &str)| Bind { key: Hotkey::named(key).unwrap(), lang: lang.to_string() };
        Keys::new(names.iter().map(bind).collect())
    }

    fn code(name: &str) -> u32 {
        Hotkey::named(name).unwrap().code.unwrap()
    }

    /// The two modifiers every system has first.
    fn two() -> (Keys, u32, u32) {
        (keys(&[(FIRST[0], "en"), (FIRST[1], "uk")]), code(FIRST[0]), code(FIRST[1]))
    }

    fn start(lang: &str) -> Action {
        Action::Start(lang.into())
    }

    #[test]
    fn every_key_can_be_named() {
        for (i, k) in KEYS.iter().enumerate() {
            assert!(KEYS[..i].iter().all(|o| o.code != k.code && o.name != k.name), "{}", k.name);
            assert_eq!(Hotkey::named(k.name), Some(Hotkey::alone(k.code)));
            if k.modifier == 0 {
                let h = Hotkey { with: CTRL | ALT, code: Some(k.code) };
                assert_eq!(Hotkey::named(&h.name()), Some(h));
            }
        }
        assert!(FIRST.iter().all(|n| Hotkey::named(n).is_some()));
        let two = Hotkey { with: CTRL | META, code: None };
        assert_eq!(Hotkey::named(&two.name()), Some(two));
        for bad in ["", "Nope", " + ", KINDS[0].1, &format!("{0} + {0}", KINDS[0].1), &format!("{} + {}", KINDS[0].1, KEYS[0].name)] {
            assert_eq!(Hotkey::named(bad), None, "{bad}");
        }
    }

    #[test]
    fn hold_and_release() {
        let (mut k, a, b) = two();
        for (code, lang) in [(a, "en"), (b, "uk")] {
            assert_eq!(k.event(code, true), (start(lang), false));
            assert_eq!(k.event(code, true), (Action::None, true));
            assert_eq!(k.event(code, false), (Action::Stop, false));
            assert!(k.held().is_none());
        }
    }

    #[test]
    fn shortcut_cancels_and_does_not_restart_on_repeat() {
        let (mut k, _, b) = two();
        k.event(b, true);
        assert_eq!(k.event(OTHER, true), (Action::Cancel, false));
        assert_eq!(k.event(OTHER, false), (Action::None, false));
        assert_eq!(k.event(b, true), (Action::None, true));
        assert_eq!(k.event(b, false), (Action::None, false));
        assert_eq!(k.event(b, true).0, start("uk"));
    }

    #[test]
    fn releasing_an_earlier_key_does_not_cancel() {
        let (mut k, a, _) = two();
        k.event(a, true);
        assert_eq!(k.event(OTHER, false).0, Action::None);
        assert_eq!(k.event(a, false).0, Action::Stop);
    }

    #[test]
    fn a_modifier_undoes_only_when_let_go_alone() {
        let (mut k, a, b) = two();
        k.binds.truncate(1);
        k.undo_key = Hotkey::first(1);
        assert_eq!(k.event(b, true), (Action::None, false));
        assert!(k.undo_modifier_down()); // Alt has to be masked now, not once it's let go
        assert_eq!(k.event(b, false), (Action::Undo, false));
        assert!(!k.undo_modifier_down());
        k.event(b, true);
        k.event(OTHER, true);
        assert_eq!(k.event(b, false), (Action::None, false));
        // While dictating it cancels, like any key.
        k.event(a, true);
        assert_eq!(k.event(b, true), (Action::Cancel, false));
        assert_eq!(k.event(b, false), (Action::None, false));
    }

    #[test]
    fn a_click_or_another_key_between_taps_prevents_the_lock() {
        let (mut k, a, b) = two();
        k.hands_free = true;
        let t = Instant::now();
        let mut ms = 0;
        let mut tap = |k: &mut Keys, code| {
            ms += 100;
            k.event_at(code, true, t + Duration::from_millis(ms - 50));
            k.event_at(code, false, t + Duration::from_millis(ms));
        };
        tap(&mut k, a);
        k.clicked();
        tap(&mut k, a);
        tap(&mut k, b); // another hotkey
        tap(&mut k, a);
        tap(&mut k, OTHER);
        tap(&mut k, a);
        assert!(!k.locked());
        tap(&mut k, a);
        assert!(k.locked());
        assert!(k.unlock() && !k.locked());
    }

    #[test]
    fn a_release_that_was_not_seen_is_made_up_for() {
        let (ctrl, alt) = (code(FIRST[0]), code(FIRST[1]));
        let mut k = keys(&[("F9", "de")]);
        k.binds[0].key.with = CTRL;
        k.event(ctrl, true);
        // The system says it's up, so F9 alone is F9 again.
        assert_eq!(k.missed(|_| Some(true)), Vec::<u32>::new());
        assert_eq!(k.missed(|_| Some(false)), [ctrl]);
        k.event(ctrl, false);
        assert_eq!(k.event(code("F9"), true), (Action::None, false));
        // And it's no undo.
        k.undo_key = Some(Hotkey::alone(alt));
        k.event(alt, true);
        k.missed(|_| Some(false));
        assert_eq!(k.event(alt, false), (Action::None, false));
    }

    #[test]
    fn a_locked_combination_keeps_its_key_hidden() {
        let (ctrl, f9) = (code(RIGHT_CTRL), code("F9"));
        let mut k = keys(&[("F9", "de")]);
        k.binds[0].key.with = CTRL;
        k.hands_free = true;
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        k.event_at(ctrl, true, at(0));
        k.event_at(f9, true, at(10));
        k.event_at(f9, false, at(20));
        k.event_at(f9, true, at(30));
        // Locked by letting go of the modifier, with the key still down and repeating.
        assert_eq!(k.event_at(ctrl, false, at(40)), (Action::None, false));
        assert!(k.locked());
        assert_eq!(k.event_at(f9, true, at(50)), (Action::None, true));
        assert_eq!(k.event_at(f9, false, at(60)), (Action::None, true));
        // Its modifiers don't cancel; without them it's another key.
        assert_eq!(k.event_at(ctrl, true, at(900)), (Action::None, false));
        k.event_at(ctrl, false, at(910));
        assert_eq!(k.event_at(f9, true, at(920)), (Action::Cancel, false));
    }

    #[test]
    fn an_undo_combination_may_grow_out_of_a_dictation_key() {
        let (ctrl, f9) = (code(RIGHT_CTRL), code("F9"));
        let mut k = keys(&[(RIGHT_CTRL, "en")]);
        k.undo_key = Some(Hotkey { with: CTRL, code: Some(f9) });
        assert_eq!(k.event(ctrl, true).0, start("en"));
        assert_eq!(k.event(f9, true), (Action::Undo, true));
        assert_eq!(k.event(ctrl, false), (Action::None, false));
        assert_eq!(k.event(f9, false), (Action::None, true));
        assert!(k.held().is_none());
    }

    #[test]
    fn other_hotkeys_are_hidden_completely() {
        let mut k = keys(&[("F9", "de")]);
        let f9 = code("F9");
        assert_eq!(k.event(f9, true), (start("de"), true));
        assert_eq!(k.event(f9, true), (Action::None, true));
        assert_eq!(k.event(f9, false), (Action::Stop, true));
        assert_eq!(k.event(code(FIRST[0]), true), (Action::None, false));
    }
}
