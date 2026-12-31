//! Checking the microphone: how loud it hears the user, without recognizing or keeping anything.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use cpal::traits::DeviceTrait;

use crate::audio;

/// What there is to tell the user.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    Waiting,
    Well,
    Nothing,
}

/// As loud as `audio::level` shows speech, and well above a quiet room.
const VOICE: f32 = 0.3;
/// This much voice in all, so that one knock isn't enough.
const ENOUGH: f32 = 0.3;
/// This long without it, and the microphone is probably off or the wrong one.
const PATIENCE: f32 = 4.0;

/// Decides from the loudness.
#[allow(dead_code)]
#[derive(Default)]
pub struct Judge {
    voice: f32,
    quiet: f32,
}

#[allow(dead_code)]
impl Judge {
    /// The loudness, 0 to 1 as in `audio::level`, during the last `dt` seconds.
    pub fn push(&mut self, level: f32, dt: f32) -> Heard {
        if level >= VOICE {
            self.voice += dt;
        } else {
            self.quiet += dt;
        }
        // Once heard, it stays: `voice` only grows.
        if self.voice >= ENOUGH {
            Heard::Well
        } else if self.quiet >= PATIENCE {
            Heard::Nothing
        } else {
            Heard::Waiting
        }
    }
}

/// The microphone is open while this lives.
#[allow(dead_code)]
pub struct Meter {
    /// The root mean square of the latest sound.
    rms: Arc<AtomicU32>,
    _stream: cpal::Stream,
}

#[allow(dead_code)]
impl Meter {
    /// Opens the microphone with this id, or the system's. May take a while: not for a window's frame.
    pub fn open(mic: Option<&str>) -> Result<Meter, String> {
        let dev = audio::microphone(mic)?;
        let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
        // Not `audio::set_level`: that one is the dictation's, which may go on in this very process.
        let rms = Arc::new(AtomicU32::new(0));
        let latest = rms.clone();
        let _stream = audio::listen(&dev, &cfg, move |mono| latest.store(audio::rms(mono).to_bits(), Relaxed))?;
        Ok(Meter { rms, _stream })
    }

    /// How loud it is right now, 0 to 1.
    pub fn level(&self) -> f32 {
        audio::loudness(f32::from_bits(self.rms.load(Relaxed)))
    }
}
