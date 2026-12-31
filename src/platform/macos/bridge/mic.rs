//! The check of the microphone, for the setup, and for the settings later. It's open only from `tad_mic_start` until
//! `tad_mic_stop` or `tad_mic_forget`, and never longer than `LIMIT`. Nothing heard is kept.

use std::ffi::c_char;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use super::{give, js};
use crate::meter::{Heard, Judge, Meter};
use crate::settings;

/// So that a window left open doesn't keep listening.
const LIMIT: Duration = Duration::from_secs(20);

struct Check {
    /// Which check is the latest: the thread of an earlier one closes its microphone.
    run: u64,
    on: bool,
    /// `Settings::mic` as it was opened.
    mic: Option<String>,
    level: f32,
    /// What the check has said; None before one.
    heard: Option<Heard>,
    problem: String,
}

static CHECK: Mutex<Check> = Mutex::new(Check { run: 0, on: false, mic: None, level: 0.0, heard: None, problem: String::new() });

fn start(c: &mut Check, mic: Option<String>) {
    c.run += 1;
    (c.on, c.mic, c.level, c.heard, c.problem) = (true, mic.clone(), 0.0, Some(Heard::Waiting), String::new());
    let run = c.run;
    std::thread::spawn(move || listen(run, mic));
}

/// Keeps the microphone on a thread of its own, as opening it may take a while.
fn listen(run: u64, mic: Option<String>) {
    let meter = match Meter::open(mic.as_deref()) {
        Ok(m) => m,
        Err(e) => {
            let mut c = CHECK.lock().unwrap();
            if c.run == run {
                (c.on, c.heard, c.problem) = (false, None, e);
            }
            return;
        }
    };
    let since = Instant::now();
    let mut last = since;
    let mut judge = Judge::default();
    loop {
        std::thread::sleep(Duration::from_millis(40));
        let (level, now) = (meter.level(), Instant::now());
        let mut c = CHECK.lock().unwrap();
        if c.run != run {
            return;
        }
        // What was told stays.
        if since.elapsed() >= LIMIT {
            (c.on, c.level) = (false, 0.0);
            return;
        }
        (c.level, c.heard) = (level, Some(judge.push(level, (now - last).as_secs_f32())));
        last = now;
    }
}

/// Opens the chosen microphone and begins to judge it anew.
#[unsafe(no_mangle)]
pub extern "C" fn tad_mic_start() {
    start(&mut CHECK.lock().unwrap(), settings::get().mic);
}

/// Closes it; what was told stays.
#[unsafe(no_mangle)]
pub extern "C" fn tad_mic_stop() {
    let mut c = CHECK.lock().unwrap();
    c.run += 1;
    (c.on, c.level) = (false, 0.0);
}

/// Closes it, and forgets what was told.
#[unsafe(no_mangle)]
pub extern "C" fn tad_mic_forget() {
    tad_mic_stop();
    let mut c = CHECK.lock().unwrap();
    (c.heard, c.problem) = (None, String::new());
}

/// How the check goes, as JSON. Another microphone chosen meanwhile is listened to instead.
#[unsafe(no_mangle)]
pub extern "C" fn tad_mic() -> *mut c_char {
    let chosen = settings::get().mic;
    let mut c = CHECK.lock().unwrap();
    if c.on && c.mic != chosen {
        start(&mut c, chosen);
    }
    let heard = match c.heard {
        None => "",
        Some(Heard::Waiting) => "waiting",
        Some(Heard::Well) => "well",
        Some(Heard::Nothing) => "nothing",
    };
    give(format!("{{\"on\":{},\"level\":{:.2},\"heard\":\"{heard}\",\"problem\":{}}}", c.on, c.level, js(&c.problem)))
}
