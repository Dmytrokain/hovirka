//! The stage of the tour and of "What's new".

use std::ffi::c_char;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::{arg, give, js};
use crate::demo::talk::{Play, Scene};
use crate::demo::{Demo, Options, Stage};
use crate::settings;
use crate::slang::SETS;

/// What each step of the tour plays. The numbers are those `Stage.swift` asks for:
/// 0 to 4 the steps with a stage, the slang one in Ukrainian; 5 the list, which has none; 6 the slang in English.
pub(super) const GROUPS: [&[Demo]; 7] = [
    &[Demo::Hold, Demo::Free],
    &[Demo::Line, Demo::Um, Demo::Undo],
    &[Demo::Name, Demo::Snippet, Demo::Own],
    &[Demo::Slang(0), Demo::Slang(1), Demo::Slang(2), Demo::Slang(3)],
    &[Demo::Friendlier, Demo::Shorter, Demo::English],
    &[],
    &[Demo::Slang(4), Demo::Slang(5), Demo::Slang(6), Demo::Slang(7)],
];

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

pub(super) static STAGE: Mutex<Option<Stage>> = Mutex::new(None);

/// What the news play.
static NEWS: Mutex<Option<Play>> = Mutex::new(None);

/// Whether the user has changed these switches since the tour was opened. Until then the stage plays
/// with them on, to show what they do.
pub(super) static COMMANDS_CHOSEN: AtomicBool = AtomicBool::new(false);

pub(super) static FILLERS_CHOSEN: AtomicBool = AtomicBool::new(false);

/// The clock of both.
pub(super) fn now() -> Duration {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed()
}

pub(super) fn on_stage<T>(f: impl FnOnce(&mut Stage) -> T) -> Option<T> {
    STAGE.lock().unwrap().as_mut().map(f)
}

/// `still` is for users who want less motion. `fresh` for a window that opens, not a step within it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_open(group: i32, still: bool, fresh: bool) {
    let Some(demos) = GROUPS.get(group as usize).copied() else { return };
    if fresh {
        COMMANDS_CHOSEN.store(false, Relaxed);
        FILLERS_CHOSEN.store(false, Relaxed);
    }
    *STAGE.lock().unwrap() = Some(Stage::new(demos, still, now()));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_play(demo: i32) {
    if let Some(&demo) = DEMOS.get(demo as usize) {
        on_stage(|s| s.play(demo, now()));
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_press() {
    on_stage(|s| s.press(now()));
}

#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_release() {
    on_stage(|s| s.release(now()));
}

/// What to draw now, as JSON. `say` and `types` are the user's own snippet, as they type it.
#[unsafe(no_mangle)]
pub extern "C" fn tad_stage_view(say: *const c_char, types: *const c_char) -> *mut c_char {
    let s = settings::get();
    let commands = s.commands || !COMMANDS_CHOSEN.load(Relaxed);
    let fillers = s.fillers || !FILLERS_CHOSEN.load(Relaxed);
    let o = Options { commands, fillers, name: s.name, service: s.service, say: arg(say), types: arg(types), slang: s.slang };
    let Some(v) = on_stage(|stage| stage.view(&o, now())) else { return give(String::new()) };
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

/// The news begin from their first scene.
#[unsafe(no_mangle)]
pub extern "C" fn tad_news_open(still: bool) {
    *NEWS.lock().unwrap() = Some(Play::new(still, now()));
}

/// `scene`: its place in `Scene::ALL`.
#[unsafe(no_mangle)]
pub extern "C" fn tad_news_play(scene: i32) {
    if let (Some(&scene), Some(play)) = (Scene::ALL.get(scene as usize), NEWS.lock().unwrap().as_mut()) {
        play.play(scene, now());
    }
}

/// What to draw now, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn tad_news_view() -> *mut c_char {
    let Some(v) = NEWS.lock().unwrap().as_mut().map(|play| play.view(now())) else { return give(String::new()) };
    let rows: Vec<String> = (v.rows.iter())
        .map(|r| {
            let side = r.who.map_or("null".into(), |w| (w as i32).to_string());
            format!("{{\"side\":{side},\"heading\":{},\"name\":{},\"text\":{},\"lang\":{},\"shown\":{:.2}}}", r.heading, js(r.name), js(&r.text), js(r.lang), r.shown)
        })
        .collect();
    let names: Vec<String> = Scene::ALL.iter().map(|s| js(s.name())).collect();
    give(format!(
        "{{\"scene\":{},\"names\":[{}],\"clock\":\"{:02}:{:02}\",\"loud\":[{:.2},{:.2}],\"rows\":[{}],\"moving\":{}}}",
        v.scene as i32,
        names.join(","),
        v.clock / 60,
        v.clock % 60,
        v.loud[0],
        v.loud[1],
        rows.join(","),
        v.moving
    ))
}
