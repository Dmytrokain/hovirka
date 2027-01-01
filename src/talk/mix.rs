//! From two streams with their own rates and habits to two even ones on one clock: what `Listener` takes.

use super::clock::Track;
use super::{RATE, Who};
use crate::audio::{self, Resampler};

/// A level counts this long after the last sound of its side, so the meter doesn't flicker between pieces.
const FRESH: f64 = 0.3;
/// How fast the meter falls, per second.
const FALL: f32 = 3.0;
/// Quieter than this on the meter is nobody's voice.
const HEARD: f32 = 0.1;
/// Silence of the others this long is worth telling: a stream without permission gives only silence.
const LONG: f64 = 60.0;

#[derive(Default)]
struct Side {
    track: Track,
    /// The rate of the device now, and what brings it to 16 kHz.
    from: Option<(u32, Resampler)>,
    level: f32,
    /// When sound came last.
    at: f64,
}

#[derive(Default)]
pub struct Mix {
    sides: [Side; 2],
    /// Seconds of the pauses that ended.
    paused: f64,
    /// Since when it's paused now.
    since: Option<f64>,
    /// The last pause that ended: sound from inside it may still come.
    last: (f64, f64),
    /// When the others were heard last, in recorded seconds.
    heard: f64,
}

impl Mix {
    pub fn new() -> Mix {
        Mix::default()
    }

    /// Sound of one side, one channel, at `rate`, which may change with the device. `at`: seconds since recording began
    /// when its last sample was heard.
    pub fn add(&mut self, who: Who, x: &[f32], rate: u32, at: f64) {
        if x.is_empty() || self.since.is_some_and(|p| at > p) || (at > self.last.0 && at <= self.last.1) {
            return;
        }
        let recorded = (at - self.paused).max(0.0);
        let side = &mut self.sides[who as usize];
        let loud = audio::loudness(audio::rms(x));
        side.level = loud.max(side.level - (at - side.at).max(0.0) as f32 * FALL);
        side.at = at;
        if who == Who::Others && loud > HEARD {
            self.heard = recorded;
        }
        if side.from.as_ref().is_none_or(|f| f.0 != rate) {
            side.from = Some((rate, Resampler::new(rate)));
        }
        if let Some((_, r)) = &mut side.from {
            side.track.add(&r.push(x), (recorded * RATE as f64).round() as usize);
        }
    }

    /// Both sides at 16 kHz, equally long, as far as both are known at `now`.
    pub fn take(&mut self, now: f64) -> (Vec<f32>, Vec<f32>) {
        let end = self.samples(now);
        let [a, b] = &mut self.sides;
        Track::both(&mut a.track, &mut b.track, end)
    }

    /// All that is left at `now`, without waiting for what may be on its way: before a pause, and at the end.
    pub fn rest(&mut self, now: f64) -> (Vec<f32>, Vec<f32>) {
        let end = self.samples(now);
        let [a, b] = &mut self.sides;
        Track::rest(&mut a.track, &mut b.track, end)
    }

    /// What is heard from now on is left out, and the time stands still.
    pub fn pause(&mut self, now: f64) {
        self.since.get_or_insert(now);
    }

    pub fn resume(&mut self, now: f64) {
        if let Some(from) = self.since.take() {
            self.paused += now - from;
            self.last = (from, now);
        }
    }

    /// How long was recorded, without the pauses.
    pub fn secs(&self, now: f64) -> f32 {
        self.recorded(now) as f32
    }

    fn recorded(&self, now: f64) -> f64 {
        (self.since.unwrap_or(now) - self.paused).max(0.0)
    }

    fn samples(&self, now: f64) -> usize {
        (self.recorded(now) * RATE as f64).round() as usize
    }

    /// How loud each side is now, 0 to 1. Falls back to 0 when nothing comes.
    pub fn levels(&self, now: f64) -> [f32; 2] {
        let paused = self.since.is_some();
        [0, 1].map(|i| if paused || now - self.sides[i].at >= FRESH { 0.0 } else { self.sides[i].level })
    }

    /// Whether nothing was heard from the others for a minute.
    pub fn others_quiet(&self, now: f64) -> bool {
        self.recorded(now) - self.heard >= LONG
    }
}
