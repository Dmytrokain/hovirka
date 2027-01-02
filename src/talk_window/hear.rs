//! The loudness of both sides before a recording, on a thread of its own: opening the devices takes a while, and their
//! streams can't leave the thread that made them.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::audio;
use crate::meter::Meter;
use crate::talk::sound::Computer;

/// As loud as speech, as in the microphone's check.
const VOICE: f32 = 0.3;
const LOOK: Duration = Duration::from_millis(50);
/// Nothing comes while nothing plays: after this long without sound, it's silent.
const SILENT: Duration = Duration::from_millis(200);

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    /// 0 to 1, as bits: me, the others.
    levels: [AtomicU32; 2],
    /// Why one of them couldn't be opened.
    problems: Mutex<[Option<String>; 2]>,
}

/// Both are open while this lives, until `stop`.
pub(super) struct Hear {
    /// `Settings::mic` as it was opened.
    pub(super) mic: Option<String>,
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
    /// Whether each side was heard at all.
    heard: [bool; 2],
}

impl Hear {
    pub(super) fn open(mic: Option<String>, ctx: egui::Context) -> Hear {
        let shared = Arc::<Shared>::default();
        let (to, chosen) = (shared.clone(), mic.clone());
        let thread = std::thread::spawn(move || listen(chosen.as_deref(), &to, &ctx));
        Hear { mic, shared, thread, heard: [false; 2] }
    }

    /// Asks to close; `closed` says when that is done.
    pub(super) fn stop(&self) {
        self.shared.stop.store(true, Relaxed);
    }

    pub(super) fn closed(&self) -> bool {
        self.thread.is_finished()
    }

    /// How loud a side is now, and whether it was heard since the start.
    pub(super) fn level(&mut self, side: usize) -> (f32, bool) {
        let level = f32::from_bits(self.shared.levels[side].load(Relaxed));
        self.heard[side] |= level >= VOICE;
        (level, self.heard[side])
    }

    pub(super) fn problem(&self, side: usize) -> Option<String> {
        self.shared.problems.lock().unwrap()[side].clone()
    }
}

impl Drop for Hear {
    fn drop(&mut self) {
        self.stop();
    }
}

fn listen(mic: Option<&str>, shared: &Arc<Shared>, ctx: &egui::Context) {
    let tell = |side: usize, e: String| shared.problems.lock().unwrap()[side] = Some(e);
    let meter = Meter::open(mic).map_err(|e| tell(0, e)).ok();
    // The computer's sound, and when it last came.
    let came = Arc::new(Mutex::new((0.0f32, Instant::now())));
    let to = came.clone();
    let mut computer = Computer::default();
    let stream = computer.open(move |x, _| *to.lock().unwrap() = (audio::rms(x), Instant::now()), |e| eprintln!("audio stream: {e}"));
    let _stream = stream.map_err(|e| tell(1, e)).ok();
    while !shared.stop.load(Relaxed) {
        shared.levels[0].store(meter.as_ref().map_or(0.0, Meter::level).to_bits(), Relaxed);
        let (rms, at) = *came.lock().unwrap();
        let others = if at.elapsed() < SILENT { audio::loudness(rms) } else { 0.0 };
        shared.levels[1].store(others.to_bits(), Relaxed);
        ctx.request_repaint();
        std::thread::sleep(LOOK);
    }
}
