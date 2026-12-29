//! Hold-to-talk key logic, kept free of Windows calls so it can be tested.

pub struct Lang {
    pub code: &'static str,
    pub name: &'static str,
}

pub const LANGS: [Lang; 2] = [Lang { code: "en", name: "English" }, Lang { code: "uk", name: "Ukrainian" }];

pub struct Hotkey {
    pub vk: u32,
    pub name: &'static str,
    /// Modifiers still reach other programs, so shortcuts and AltGr characters keep working.
    /// Any other hotkey is hidden from them.
    pub modifier: bool,
}

const fn hotkey(vk: u32, name: &'static str, modifier: bool) -> Hotkey {
    Hotkey { vk, name, modifier }
}

/// The keys offered in the settings. Not Shift: holding it turns on Filter Keys.
pub const HOTKEYS: [Hotkey; 8] = [
    hotkey(0xA3, "Right Ctrl", true),
    hotkey(0xA5, "Right Alt", true),
    hotkey(0x5D, "Menu key", false),
    hotkey(0x2D, "Insert", false),
    hotkey(0x91, "Scroll Lock", false),
    hotkey(0x77, "F8", false),
    hotkey(0x78, "F9", false),
    hotkey(0x79, "F10", false),
];

/// For each of `LANGS`, its place in `HOTKEYS`, or None if switched off.
pub type Binds = [Option<usize>; LANGS.len()];

const VK_LCONTROL: u32 = 0xA2;
/// Layouts with AltGr send a fake Left Ctrl with this scan code along with Right Alt.
const ALTGR_FAKE_CTRL_SCAN: u32 = 0x21D;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    None,
    /// Dictate in this one of `LANGS`.
    Start(usize),
    Stop,
    Cancel,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Idle,
    Active,
    /// Cancelled, but the key is still down.
    Dead,
}

pub struct Keys {
    pub binds: Binds,
    state: State,
    key: usize, // the hotkey held, unless idle
}

impl Keys {
    pub fn new(binds: Binds) -> Keys {
        Keys { binds, state: State::Idle, key: 0 }
    }

    /// The hotkey being held, if any.
    pub fn held(&self) -> Option<&'static Hotkey> {
        (self.state != State::Idle).then(|| &HOTKEYS[self.key])
    }

    /// Takes a key press or release. Returns what to do, and whether to hide the event from other programs.
    pub fn event(&mut self, vk: u32, scan: u32, down: bool) -> (Action, bool) {
        if vk == VK_LCONTROL && scan == ALTGR_FAKE_CTRL_SCAN {
            return (Action::None, false);
        }
        if self.state == State::Idle {
            if down {
                for (lang, bind) in self.binds.iter().enumerate() {
                    if let Some(k) = bind.filter(|&k| HOTKEYS[k].vk == vk) {
                        (self.state, self.key) = (State::Active, k);
                        return (Action::Start(lang), !HOTKEYS[k].modifier);
                    }
                }
            }
            return (Action::None, false);
        }
        let hotkey = &HOTKEYS[self.key];
        if vk == hotkey.vk {
            if down {
                return (Action::None, true); // auto-repeat
            }
            let action = if self.state == State::Active { Action::Stop } else { Action::None };
            self.state = State::Idle;
            return (action, !hotkey.modifier);
        }
        if down && self.state == State::Active {
            self.state = State::Dead;
            return (Action::Cancel, false);
        }
        (Action::None, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RCTRL: u32 = 0xA3;
    const RALT: u32 = 0xA5;
    const F9: u32 = 0x78;

    fn keys() -> Keys {
        Keys::new([Some(0), Some(1)])
    }

    #[test]
    fn hold_and_release() {
        let mut k = keys();
        assert_eq!(k.event(RCTRL, 0, true), (Action::Start(0), false));
        assert_eq!(k.event(RCTRL, 0, true), (Action::None, true));
        assert_eq!(k.event(RCTRL, 0, false), (Action::Stop, false));
        assert!(k.held().is_none());
    }

    #[test]
    fn altgr_layout_is_not_cancelled_by_its_fake_ctrl() {
        let mut k = keys();
        assert_eq!(k.event(VK_LCONTROL, 0x21D, true), (Action::None, false));
        assert_eq!(k.event(RALT, 0, true), (Action::Start(1), false));
        assert_eq!(k.event(VK_LCONTROL, 0x21D, true), (Action::None, false));
        assert_eq!(k.event(VK_LCONTROL, 0x21D, false), (Action::None, false));
        assert_eq!(k.event(RALT, 0, false), (Action::Stop, false));
    }

    #[test]
    fn shortcut_cancels_and_does_not_restart_on_repeat() {
        let mut k = keys();
        k.event(RALT, 0, true);
        assert_eq!(k.event(0x55, 0, true), (Action::Cancel, false)); // AltGr+U
        assert_eq!(k.event(0x55, 0, false), (Action::None, false));
        assert_eq!(k.event(RALT, 0, true), (Action::None, true));
        assert_eq!(k.event(RALT, 0, false), (Action::None, false));
        assert_eq!(k.event(RALT, 0, true).0, Action::Start(1));
    }

    #[test]
    fn releasing_an_earlier_key_does_not_cancel() {
        let mut k = keys();
        k.event(RCTRL, 0, true);
        assert_eq!(k.event(0x41, 0, false).0, Action::None);
        assert_eq!(k.event(RCTRL, 0, false).0, Action::Stop);
    }

    #[test]
    fn other_hotkeys_are_hidden_completely() {
        let mut k = Keys::new([Some(6), None]);
        assert_eq!(k.event(F9, 0, true), (Action::Start(0), true));
        assert_eq!(k.event(F9, 0, true), (Action::None, true));
        assert_eq!(k.event(F9, 0, false), (Action::Stop, true));
        // Switched off, or not chosen.
        assert_eq!(k.event(RALT, 0, true), (Action::None, false));
        assert_eq!(k.event(RCTRL, 0, true), (Action::None, false));
    }
}
