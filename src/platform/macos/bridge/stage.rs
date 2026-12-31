//! The stage of the tour and of "What's new".

use std::ffi::c_char;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{arg, give, js, slang};
use crate::demo::{Demo, Options, Stage};
use crate::settings;
use crate::slang::SETS;

/// What each step of the tour plays, and after them what the news play. The numbers are those `Stage.swift` asks for:
/// 0 to 4 the steps with a stage, the slang one in Ukrainian; 5 the list, which has none; 6 the slang in English; 7 the news.
pub(super) const GROUPS: [&[Demo]; 8] = [
    &[Demo::Hold, Demo::Free],
    &[Demo::Line, Demo::Um, Demo::Undo],
    &[Demo::Name, Demo::Snippet, Demo::Own],
    &[Demo::Slang(0), Demo::Slang(1), Demo::Slang(2), Demo::Slang(3)],
    &[Demo::Friendlier, Demo::Shorter, Demo::English],
    &[],
    &[Demo::Slang(4), Demo::Slang(5), Demo::Slang(6), Demo::Slang(7)],
    &[Demo::Friendlier, Demo::Slang(0), Demo::Free, Demo::Line, Demo::Snippet],
];

const NEWS_GROUP: i32 = 7;

/// The news for who has no slang, and for who has English slang and no Ukrainian one before it.
const NEWS_WITHOUT_SLANG: &[Demo] = &[Demo::Friendlier, Demo::Free, Demo::Line, Demo::Snippet];
const NEWS_IN_ENGLISH: &[Demo] = &[Demo::Friendlier, Demo::Slang(4), Demo::Free, Demo::Line, Demo::Snippet];

/// Where the sentences of the sets begin in `DEMOS`, in the order of `slang::SETS`.
pub(super) const SLANG: usize = 11;

/// In the order of `Demo`, whose place in it is what the window knows it by.
pub(super) const DEMOS: [Demo; SLANG + SETS.len()] = [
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
    Demo::Slang(0),
    Demo::Slang(1),
    Demo::Slang(2),
    Demo::Slang(3),
    Demo::Slang(4),
    Demo::Slang(5),
    Demo::Slang(6),
    Demo::Slang(7),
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
    let Some(mut demos) = GROUPS.get(group as usize).copied() else { return };
    if group == NEWS_GROUP {
        demos = match slang::first_lang(&settings::get()) {
            None => NEWS_WITHOUT_SLANG,
            Some("en") => NEWS_IN_ENGLISH,
            Some(_) => demos,
        };
    }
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
    // The text in parts, so that the window doesn't count bytes to mark the slang.
    let mut typed = Vec::new();
    let mut at = 0;
    for m in &v.marks {
        typed.push((v.typed.get(at..m.start), false));
        typed.push((v.typed.get(m.clone()), true));
        at = m.end;
    }
    typed.push((v.typed.get(at..), false));
    let typed: Vec<String> = typed.iter().filter_map(|&(t, slang)| t.filter(|t| !t.is_empty()).map(|t| format!("{{\"text\":{},\"slang\":{slang}}}", js(t)))).collect();
    let words: Vec<String> = v.words.iter().map(|w| format!("{{\"text\":{},\"look\":{}}}", js(&w.text), w.look as i32)).collect();
    give(format!(
        "{{\"demo\":{},\"typed\":[{}],\"words\":[{}],\"lang\":{},\"lit\":{},\"loud\":{:.2},\"hint\":{},\"moving\":{}}}",
        DEMOS.iter().position(|d| *d == v.demo).unwrap_or(0),
        typed.join(","),
        words.join(","),
        js(v.lang),
        v.lit,
        v.loud,
        js(v.hint),
        v.moving
    ))
}
