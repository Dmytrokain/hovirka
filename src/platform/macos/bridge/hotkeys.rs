//! Choosing a hotkey by pressing it.

use std::sync::Mutex;
use std::time::Instant;

use super::{Recording, change, js, tad_ui_refresh};
use crate::keys::{Hotkey, Pressed, Recorder, judge};
use crate::langs;
use crate::settings::{self, Slot};
use crate::tr::{fill, tr};

/// What the window says under a hotkey.
pub(super) struct Note {
    slot: Slot,
    text: String,
    /// It's a refusal, not a piece of advice.
    bad: bool,
    /// The hotkey that someone else has, which the two can swap.
    swap: Option<Hotkey>,
}

pub(super) struct Choosing {
    /// The hotkey being chosen, what keeps the keys coming here, and since when.
    now: Option<(Slot, Recording, Instant)>,
    keys: Option<Recorder>,
    /// What is held so far.
    holding: String,
    /// What the keys came to, until the state is next asked for: the event tap must return fast.
    done: Option<Pressed>,
    note: Option<Note>,
}

pub(super) static CHOOSING: Mutex<Choosing> = Mutex::new(Choosing { now: None, keys: None, holding: String::new(), done: None, note: None });

impl Choosing {
    /// Gives the keys back.
    fn end(&mut self) {
        (self.now, self.keys, self.done) = (None, None, None);
        self.holding.clear();
    }
}

/// Caps Lock and Fn: the event tap doesn't see them let go, so they can't be held to dictate.
pub(super) const CAPS_LOCK: u32 = 57;

pub(super) const FN: u32 = 63;

/// Called in the event tap for every key while one is being chosen.
pub(super) fn pressed(code: u32, down: bool) {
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
    super::super::on_main(|_| unsafe { tad_ui_refresh() });
}

/// Takes what was pressed, on the main thread.
pub(super) fn keep_chosen() {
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
pub(super) fn offer(slot: Slot, hotkey: Hotkey, tip: Option<String>) {
    let s = settings::get();
    let note = match s.user_of(hotkey, slot) {
        Some(other) => {
            let who = match other {
                Slot::Lang(i) => tr(s.binds.get(i).and_then(|b| langs::name(&b.lang)).unwrap_or("?")),
                Slot::Undo => tr("The undo key"),
            };
            let text = fill("{who} uses {key} already.", &[("who", who), ("key", &hotkey.shown())]);
            Some(Note { slot, text, bad: true, swap: Some(hotkey) })
        }
        None => {
            change(|s| s.give(slot, hotkey));
            tip.map(|text| Note { slot, text, bad: false, swap: None })
        }
    };
    CHOOSING.lock().unwrap().note = note;
}

/// The window's number for a hotkey: a language's place, or -1 for undoing.
pub(super) fn slot(i: i32) -> Slot {
    usize::try_from(i).map_or(Slot::Undo, Slot::Lang)
}

pub(super) fn number(slot: Slot) -> i64 {
    match slot {
        Slot::Lang(i) => i as i64,
        Slot::Undo => -1,
    }
}

/// Starts choosing a hotkey: every key comes here until one is chosen, Esc, or `tad_record_stop`.
#[unsafe(no_mangle)]
pub extern "C" fn tad_record(i: i32) {
    forget();
    let recording = super::super::record(pressed);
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
    forget();
    match slot(i) {
        Slot::Undo => change(|s| s.undo_key = None),
        Slot::Lang(n) => {
            if let Some(first) = Hotkey::first(n) {
                offer(Slot::Lang(n), first, None);
            }
        }
    }
}

/// What the window shows of it.
pub(super) fn state() -> String {
    let c = CHOOSING.lock().unwrap();
    let note = c.note.as_ref().map_or("null".to_string(), |n| {
        format!("{{\"slot\":{},\"text\":{},\"bad\":{},\"swap\":{}}}", number(n.slot), js(&n.text), n.bad, n.swap.is_some())
    });
    let recording = c.now.as_ref().map_or("null".to_string(), |n| number(n.0).to_string());
    format!("\"recording\":{recording},\"holding\":{},\"note\":{note}", js(&c.holding))
}

/// Forgets what is being chosen and what was said about a key.
pub(super) fn forget() {
    let mut c = CHOOSING.lock().unwrap();
    c.end();
    c.note = None;
}
