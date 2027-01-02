//! How loud both sides are before a recording, for the screen of a new conversation. The devices are open on a thread
//! of their own, only while the window asks again and again. Nothing heard is kept.

use std::ffi::c_char;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{give, js};
use crate::meter::Meter;
use crate::talk::sound::Computer;
use crate::{audio, settings};

/// As loud as speech, as in the microphone's check.
const VOICE: f32 = 0.3;
const LOOK: Duration = Duration::from_millis(50);
/// Nothing comes while nothing plays: after this long without sound, it's silent.
const SILENT: Duration = Duration::from_millis(200);
/// Not asked for this long, they close: nobody is looking.
const FORGOTTEN: Duration = Duration::from_secs(2);

struct Hear {
    /// Which opening is the latest: the thread of an earlier one closes its devices.
    run: u64,
    on: bool,
    /// `Settings::mic` as it was opened.
    mic: Option<String>,
    asked: Option<Instant>,
    /// Me, the others.
    levels: [f32; 2],
    /// Whether each side was heard at all.
    heard: [bool; 2],
    /// Why one of them couldn't be opened.
    problems: [String; 2],
    /// Those that have devices open, or are still closing them.
    threads: Vec<JoinHandle<()>>,
}

static HEAR: Mutex<Hear> =
    Mutex::new(Hear { run: 0, on: false, mic: None, asked: None, levels: [0.0; 2], heard: [false; 2], problems: [String::new(), String::new()], threads: Vec::new() });

fn stop(h: &mut Hear) {
    h.run += 1;
    (h.on, h.levels) = (false, [0.0; 2]);
}

/// Closes them, and gives what to wait for until they are closed.
pub(super) fn close() -> Vec<JoinHandle<()>> {
    let mut h = HEAR.lock().unwrap();
    stop(&mut h);
    std::mem::take(&mut h.threads)
}

fn listen(run: u64, mic: Option<String>) {
    let tell = |side: usize, e: String| {
        let mut h = HEAR.lock().unwrap();
        if h.run == run {
            h.problems[side] = e;
        }
    };
    let meter = Meter::open(mic.as_deref()).map_err(|e| tell(0, e)).ok();
    // The computer's sound, and when it last came. Opening it is when macOS asks for its permission.
    let came = Arc::new(Mutex::new((0.0f32, Instant::now())));
    let to = came.clone();
    let mut computer = Computer::default();
    let stream = computer.open(move |x, _| *to.lock().unwrap() = (audio::rms(x), Instant::now()), |e| eprintln!("audio stream: {e}"));
    let _stream = stream.map_err(|e| tell(1, e)).ok();
    loop {
        std::thread::sleep(LOOK);
        let mine = meter.as_ref().map_or(0.0, Meter::level);
        let (rms, at) = *came.lock().unwrap();
        let others = if at.elapsed() < SILENT { audio::loudness(rms) } else { 0.0 };
        let mut h = HEAR.lock().unwrap();
        if h.run != run {
            return;
        }
        if h.asked.is_none_or(|t| t.elapsed() >= FORGOTTEN) {
            stop(&mut h);
            return;
        }
        h.levels = [mine, others];
        h.heard = [h.heard[0] || mine >= VOICE, h.heard[1] || others >= VOICE];
    }
}

/// `want`: the bars are seen, so the devices are to be open, and the microphone the chosen one. Returns the bars as
/// JSON. Called many times a second.
#[unsafe(no_mangle)]
pub extern "C" fn tad_hear(want: bool) -> *mut c_char {
    let chosen = settings::get().mic;
    let mut h = HEAR.lock().unwrap();
    h.threads.retain(|t| !t.is_finished());
    if h.on && (!want || h.mic != chosen) {
        stop(&mut h);
    }
    if want {
        h.asked = Some(Instant::now());
        // Not before the last ones are closed.
        if !h.on && h.threads.is_empty() {
            h.run += 1;
            (h.on, h.mic, h.heard, h.problems) = (true, chosen.clone(), [false; 2], Default::default());
            let run = h.run;
            h.threads.push(std::thread::spawn(move || listen(run, chosen)));
        }
    }
    give(format!(
        "{{\"mine\":{:.2},\"others\":{:.2},\"heardMine\":{},\"heardOthers\":{},\"mineProblem\":{},\"othersProblem\":{}}}",
        h.levels[0],
        h.levels[1],
        h.heard[0],
        h.heard[1],
        js(&h.problems[0]),
        js(&h.problems[1])
    ))
}
