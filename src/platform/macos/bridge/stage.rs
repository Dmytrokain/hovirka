//! The stage of the tour and of "What's new".

use std::ffi::c_char;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{arg, give, js};
use crate::demo::{Demo, Options, Stage};
use crate::settings;

/// What each step of the tour plays, and last what the news play.
pub(super) const GROUPS: [&[Demo]; 6] = [
    &[Demo::Hold],
    &[Demo::Free],
    &[Demo::Line, Demo::Um, Demo::Undo],
    &[Demo::Name, Demo::Snippet, Demo::Own],
    &[Demo::Friendlier, Demo::Shorter, Demo::English],
    &[Demo::Friendlier, Demo::Free, Demo::Line, Demo::Undo, Demo::Snippet],
];

/// In the order of `Demo`, whose place in it is what the window knows it by.
pub(super) const DEMOS: [Demo; 11] = [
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
pub(super) static STAGES: Mutex<[Option<Stage>; 2]> = Mutex::new([None, None]);

/// Whether the user has changed these switches since the tour or the news were opened. Until then the stage plays
/// with them on, to show what they do.
pub(super) static COMMANDS_CHOSEN: AtomicBool = AtomicBool::new(false);

pub(super) static FILLERS_CHOSEN: AtomicBool = AtomicBool::new(false);

/// The stages' clock.
pub(super) fn now() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

pub(super) fn on_stage<T>(window: i32, f: impl FnOnce(&mut Stage) -> T) -> Option<T> {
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
    let o = Options { commands, fillers, name: s.name, service: s.service, say: arg(say), types: arg(types), slang: s.slang };
    let Some(v) = on_stage(window, |stage| stage.view(&o, now())) else { return give(String::new()) };
    let words: Vec<String> = v.words.iter().map(|w| format!("{{\"text\":{},\"look\":{}}}", js(&w.text), w.look as i32)).collect();
    give(format!(
        "{{\"demo\":{},\"typed\":{},\"words\":[{}],\"lang\":{},\"lit\":{},\"loud\":{:.2},\"hint\":{},\"moving\":{}}}",
        DEMOS.iter().position(|d| *d == v.demo).unwrap_or(0),
        js(&v.typed),
        words.join(","),
        js(v.lang),
        v.lit,
        v.loud,
        js(v.hint),
        v.moving
    ))
}
