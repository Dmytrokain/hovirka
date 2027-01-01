//! From two streams with their own rates and habits to two even ones on one clock: what `Listener` takes.

use super::Who;

pub struct Mix {}

impl Mix {
    pub fn new() -> Mix {
        todo!()
    }

    /// Sound of one side, one channel, at `rate`, which may change with the device. `at`: seconds since recording began
    /// when its last sample was heard.
    pub fn add(&mut self, _who: Who, _x: &[f32], _rate: u32, _at: f64) {
        todo!()
    }

    /// Both sides at 16 kHz, equally long, as far as both are known at `now`.
    pub fn take(&mut self, _now: f64) -> (Vec<f32>, Vec<f32>) {
        todo!()
    }

    /// What is heard from now on is left out, and the time stands still.
    pub fn pause(&mut self, _now: f64) {
        todo!()
    }

    pub fn resume(&mut self, _now: f64) {
        todo!()
    }

    /// How long was recorded, without the pauses.
    pub fn secs(&self, _now: f64) -> f32 {
        todo!()
    }

    /// How loud each side is now, 0 to 1. Falls back to 0 when nothing comes.
    pub fn levels(&self, _now: f64) -> [f32; 2] {
        todo!()
    }

    /// Whether nothing was heard from the others for a minute.
    pub fn others_quiet(&self, _now: f64) -> bool {
        todo!()
    }
}
