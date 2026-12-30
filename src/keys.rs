//! Hold-to-talk key logic, kept free of Windows calls so it can be tested.

use std::time::{Duration, Instant};

/// A press shorter than this is a tap. `audio` throws away recordings that short, so a tap alone types nothing.
pub const TAP: Duration = Duration::from_millis(300);
/// The longest pause between two taps that switch to dictating with no key held.
const BETWEEN_TAPS: Duration = Duration::from_millis(400);

pub struct Hotkey {
    /// The system's code for the key: see `event`.
    pub code: u32,
    pub name: &'static str,
    /// Modifiers still reach other programs, so shortcuts and AltGr characters keep working.
    /// Any other hotkey is hidden from them, where the system allows it.
    pub modifier: bool,
}

const fn modifier(code: u32, name: &'static str) -> Hotkey {
    Hotkey { code, name, modifier: true }
}

const fn plain(code: u32, name: &'static str) -> Hotkey {
    Hotkey { code, name, modifier: false }
}

/// The keys offered in the settings, best first. Not Shift: Windows turns on Filter Keys when it's held.
/// Virtual key codes.
#[cfg(windows)]
pub const HOTKEYS: &[Hotkey] = &[
    modifier(0xA3, "Right Ctrl"),
    modifier(0xA5, "Right Alt"),
    plain(0x5D, "Menu key"),
    plain(0x2D, "Insert"),
    plain(0x91, "Scroll Lock"),
    plain(0x70, "F1"),
    plain(0x71, "F2"),
    plain(0x72, "F3"),
    plain(0x73, "F4"),
    plain(0x74, "F5"),
    plain(0x75, "F6"),
    plain(0x76, "F7"),
    plain(0x77, "F8"),
    plain(0x78, "F9"),
    plain(0x79, "F10"),
    plain(0x7A, "F11"),
    plain(0x7B, "F12"),
];

/// Mac virtual key codes.
#[cfg(target_os = "macos")]
pub const HOTKEYS: &[Hotkey] = &[
    modifier(61, "Right Option"),
    modifier(54, "Right Command"),
    modifier(62, "Right Control"),
    plain(122, "F1"),
    plain(120, "F2"),
    plain(99, "F3"),
    plain(118, "F4"),
    plain(96, "F5"),
    plain(97, "F6"),
    plain(98, "F7"),
    plain(100, "F8"),
    plain(101, "F9"),
    plain(109, "F10"),
    plain(103, "F11"),
    plain(111, "F12"),
];

/// X11 key codes: the kernel's, plus 8.
#[cfg(target_os = "linux")]
pub const HOTKEYS: &[Hotkey] = &[
    modifier(105, "Right Ctrl"),
    modifier(108, "Right Alt"),
    plain(135, "Menu key"),
    plain(118, "Insert"),
    plain(78, "Scroll Lock"),
    plain(67, "F1"),
    plain(68, "F2"),
    plain(69, "F3"),
    plain(70, "F4"),
    plain(71, "F5"),
    plain(72, "F6"),
    plain(73, "F7"),
    plain(74, "F8"),
    plain(75, "F9"),
    plain(76, "F10"),
    plain(95, "F11"),
    plain(96, "F12"),
];

/// A chosen hotkey (its place in `HOTKEYS`) and the code of the language it dictates in.
#[derive(Clone, Debug, PartialEq)]
pub struct Bind {
    pub key: usize,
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
    /// The place in `HOTKEYS` of the key that takes back the last text.
    pub undo_key: Option<usize>,
    state: State,
    key: usize, // the hotkey held or locked, unless idle
    /// When the held key went down; None after a click, which makes it no tap.
    pressed: Option<Instant>,
    /// The last tap: which hotkey, and when it was let go.
    tapped: Option<(usize, Instant)>,
    /// Whether the held key was pressed soon after a tap of it.
    second: bool,
    /// While the undo key is down: whether nothing else has been pressed with it.
    undo_down: Option<bool>,
}

impl Keys {
    pub const fn new(binds: Vec<Bind>) -> Keys {
        Keys { binds, hands_free: false, undo_key: None, state: State::Idle, key: 0, pressed: None, tapped: None, second: false, undo_down: None }
    }

    /// The hotkey being held, if any.
    pub fn held(&self) -> Option<&'static Hotkey> {
        matches!(self.state, State::Active | State::Dead).then(|| &HOTKEYS[self.key])
    }

    /// Whether it is dictating with no key held, after two quick taps.
    pub fn locked(&self) -> bool {
        self.state == State::Locked
    }

    /// Whether a modifier is down that will take back the last text when let go.
    pub fn undo_modifier_down(&self) -> bool {
        self.undo_down.is_some() && self.undo_key.is_some_and(|k| HOTKEYS[k].modifier)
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

    /// Whether this key is one of the chosen ones.
    pub fn is_hotkey(&self, code: u32) -> bool {
        self.binds.iter().map(|b| b.key).chain(self.undo_key).any(|k| HOTKEYS[k].code == code)
    }

    /// Takes a key press or release. Returns what to do, and whether to hide the event from other programs.
    pub fn event(&mut self, code: u32, down: bool) -> (Action, bool) {
        self.event_at(code, down, Instant::now())
    }

    pub fn event_at(&mut self, code: u32, down: bool, at: Instant) -> (Action, bool) {
        // Only a tap with nothing pressed since counts.
        let tapped = if down { self.tapped.take() } else { None };
        if let Some(done) = self.undo_event(code, down) {
            return done;
        }
        if let (true, Some(alone)) = (down, &mut self.undo_down) {
            *alone = false;
        }
        if self.state == State::Idle {
            if let (true, Some(b)) = (down, self.binds.iter().find(|b| HOTKEYS[b.key].code == code)) {
                (self.state, self.key, self.pressed) = (State::Active, b.key, Some(at));
                self.second = tapped.is_some_and(|(key, up)| key == b.key && at.duration_since(up) <= BETWEEN_TAPS);
                return (Action::Start(b.lang.clone()), !HOTKEYS[b.key].modifier);
            }
            return (Action::None, false);
        }
        let hotkey = &HOTKEYS[self.key];
        if code == hotkey.code {
            if self.state == State::Locked {
                if !down {
                    return (Action::None, !hotkey.modifier);
                }
                self.state = State::Dead;
                return (Action::Stop, !hotkey.modifier);
            }
            if down {
                return (Action::None, true); // auto-repeat
            }
            let mut action = Action::None;
            if self.state == State::Active {
                action = Action::Stop;
                if self.hands_free && self.pressed.is_some_and(|p| at.duration_since(p) < TAP) {
                    if self.second {
                        self.state = State::Locked;
                        return (Action::None, !hotkey.modifier);
                    }
                    self.tapped = Some((self.key, at));
                }
            }
            self.state = State::Idle;
            return (action, !hotkey.modifier);
        }
        if down && matches!(self.state, State::Active | State::Locked) {
            // With no key held there is no release to wait for.
            self.state = if self.state == State::Active { State::Dead } else { State::Idle };
            return (Action::Cancel, false);
        }
        (Action::None, false)
    }

    /// The same as `event`, if this is about the undo key.
    fn undo_event(&mut self, code: u32, down: bool) -> Option<(Action, bool)> {
        let key = &HOTKEYS[self.undo_key?];
        if key.code != code || self.binds.iter().any(|b| HOTKEYS[b.key].code == code) {
            return None;
        }
        let hide = !key.modifier;
        if !down {
            // A modifier may be the start of a shortcut, so it only acts when let go alone.
            let alone = self.undo_down.take()?;
            return Some((if key.modifier && alone { Action::Undo } else { Action::None }, hide));
        }
        if self.undo_down.is_some() {
            return Some((Action::None, hide)); // auto-repeat
        }
        // With a dictation key held, it's a shortcut like any other.
        if !matches!(self.state, State::Idle | State::Locked) {
            return None;
        }
        self.undo_down = Some(true);
        Some((if key.modifier { Action::None } else { Action::Undo }, hide))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: u32 = 0xFFFF;

    fn keys(names: &[(&str, &str)]) -> Keys {
        let bind = |(key, lang): &(&str, &str)| Bind { key: HOTKEYS.iter().position(|h| h.name == *key).unwrap(), lang: lang.to_string() };
        Keys::new(names.iter().map(bind).collect())
    }

    /// The two modifiers every system has first.
    fn two() -> (Keys, u32, u32) {
        (keys(&[(HOTKEYS[0].name, "en"), (HOTKEYS[1].name, "uk")]), HOTKEYS[0].code, HOTKEYS[1].code)
    }

    fn start(lang: &str) -> Action {
        Action::Start(lang.into())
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
        k.undo_key = Some(1);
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
    fn other_hotkeys_are_hidden_completely() {
        let mut k = keys(&[("F9", "de")]);
        let f9 = HOTKEYS.iter().find(|h| h.name == "F9").unwrap().code;
        assert_eq!(k.event(f9, true), (start("de"), true));
        assert_eq!(k.event(f9, true), (Action::None, true));
        assert_eq!(k.event(f9, false), (Action::Stop, true));
        assert_eq!(k.event(HOTKEYS[0].code, true), (Action::None, false));
    }
}
