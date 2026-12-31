//! Short, quiet sounds as dictation begins, as the text is typed, and when something is wrong. They are made here, not
//! read from files.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Off,
    Drops,
    Soft,
    Wood,
}

impl Set {
    /// In the order they are offered in.
    pub const ALL: [Set; 4] = [Set::Off, Set::Drops, Set::Soft, Set::Wood];

    /// As in the settings file.
    pub fn id(self) -> &'static str {
        ["off", "drops", "soft", "wood"][self as usize]
    }

    /// In English: show it through `tr`.
    pub fn name(self) -> &'static str {
        ["Off", "Drops", "Gentle", "Wood"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Start,
    Done,
    Problem,
}

/// A short tone that slides from one pitch to another.
struct Note {
    /// Hz at its beginning and end.
    from: f64,
    to: f64,
    /// When it begins and how long it lasts, in seconds.
    at: f64,
    lasts: f64,
    /// How much of a second tone, out of tune with the first, colors it.
    over: f64,
}

const fn note(from: f64, to: f64, at: f64, lasts: f64, over: f64) -> Note {
    Note { from, to, at, lasts, over }
}

/// As approved in `harness/design/12-presence.js`.
fn notes(set: Set, sound: Sound) -> &'static [Note] {
    match (set, sound) {
        (Set::Off, _) => &[],
        (Set::Drops, Sound::Start) => &const { [note(420.0, 980.0, 0.0, 0.13, 0.05)] },
        (Set::Drops, Sound::Done) => &const { [note(980.0, 430.0, 0.0, 0.15, 0.05)] },
        (Set::Drops, Sound::Problem) => &const { [note(420.0, 240.0, 0.0, 0.2, 0.1), note(420.0, 240.0, 0.17, 0.22, 0.1)] },
        (Set::Soft, Sound::Start) => &const { [note(523.0, 523.0, 0.0, 0.16, 0.15), note(784.0, 784.0, 0.07, 0.24, 0.1)] },
        (Set::Soft, Sound::Done) => &const { [note(784.0, 784.0, 0.0, 0.14, 0.1), note(523.0, 523.0, 0.07, 0.26, 0.12)] },
        (Set::Soft, Sound::Problem) => &const { [note(330.0, 330.0, 0.0, 0.16, 0.2), note(262.0, 262.0, 0.12, 0.3, 0.2)] },
        (Set::Wood, Sound::Start) => &const { [note(410.0, 390.0, 0.0, 0.07, 0.5), note(620.0, 590.0, 0.075, 0.09, 0.45)] },
        (Set::Wood, Sound::Done) => &const { [note(620.0, 590.0, 0.0, 0.07, 0.45), note(410.0, 390.0, 0.075, 0.1, 0.5)] },
        (Set::Wood, Sound::Problem) => &const { [note(300.0, 285.0, 0.0, 0.08, 0.6), note(300.0, 285.0, 0.12, 0.1, 0.6)] },
    }
}

/// The sound at this rate, one channel, -1 to 1. Empty for `Set::Off`.
pub fn samples(set: Set, sound: Sound, rate: u32) -> Vec<f32> {
    let notes = notes(set, sound);
    if notes.is_empty() {
        return Vec::new();
    }
    let sr = rate as f64;
    let end = notes.iter().fold(0f64, |m, n| m.max(n.at + n.lasts));
    let mut out = vec![0f32; (sr * (end + 0.05)).ceil() as usize];
    for note in notes {
        let (first, n) = ((note.at * sr) as usize, (note.lasts * sr) as usize);
        let mut phase = 0.0;
        for i in 0..n {
            let x = i as f64 / n as f64;
            phase += std::f64::consts::TAU * (note.from + (note.to - note.from) * x) / sr;
            // A quick rise and a soft fall, so that neither edge clicks.
            let loud = (i as f64 / (sr * 0.006)).min(1.0) * (-5.0 * x).exp() * ((n - i) as f64 / (sr * 0.01)).min(1.0);
            out[first + i] += (0.22 * loud * (phase.sin() + note.over * (2.76 * phase).sin())) as f32;
        }
    }
    out
}

/// Plays it on the system's output, without waiting. Nothing happens if that isn't possible.
pub fn play(set: Set, sound: Sound) {
    send(set, Some(sound));
}

/// Opens the output, as a sound may follow soon: a Bluetooth speaker that rests would lose it while it wakes up.
pub fn wake(set: Set) {
    send(set, None);
}

fn send(set: Set, sound: Option<Sound>) {
    // One thread for the whole run: the stream stays on it, and opening a device may take a while.
    static PLAYER: LazyLock<Sender<(Set, Option<Sound>)>> = LazyLock::new(|| {
        let (tx, rx) = mpsc::channel();
        _ = std::thread::Builder::new().name("sounds".into()).spawn(move || run(rx));
        tx
    });
    if set != Set::Off {
        _ = PLAYER.send((set, sound));
    }
}

/// How fast a sound is cut off by the next one, in seconds.
const FADE: f32 = 0.005;
/// How long after its opening the output may still lose what it's given.
const WAKING: Duration = Duration::from_millis(500);
/// How long the output stays open after its last use, so that it's awake for the next sound.
const LINGER: Duration = Duration::from_secs(20);

/// The output is open only around dictations: otherwise the computer doesn't sleep, and Bluetooth headphones don't rest.
fn run(rx: Receiver<(Set, Option<Sound>)>) {
    let mut open: Option<Output> = None;
    loop {
        let next = match open {
            Some(_) => rx.recv_timeout(Duration::from_secs(1)),
            None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match next {
            Ok(first) => {
                // Only the latest matters, if several came while a device was being opened.
                let wanted = std::iter::once(first).chain(rx.try_iter()).filter_map(|(set, sound)| Some((set, sound?))).last();
                // The user may have put on headphones meanwhile.
                if open.as_ref().is_some_and(|o| o.broken.load(Relaxed) || o.id != Output::id()) {
                    open = None;
                }
                if open.is_none() {
                    open = Output::open();
                }
                if let Some(o) = &mut open {
                    o.used = Instant::now();
                    if let Some((set, sound)) = wanted {
                        o.play(set, sound);
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                if open.as_ref().is_some_and(|o| o.used.elapsed() > LINGER) {
                    open = None;
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// What the device is being given.
#[derive(Default)]
struct Voice {
    wave: Vec<f32>,
    at: usize,
}

impl Voice {
    /// Cuts off what is playing over `fade` samples, and goes on with `wave`.
    fn then(&mut self, wave: Vec<f32>, fade: usize) {
        let rest = &self.wave[self.at.min(self.wave.len())..];
        let n = rest.len().min(fade);
        let mut all: Vec<f32> = (0..n).map(|i| rest[i] * (1.0 - (i + 1) as f32 / n as f32)).collect();
        all.extend(wave);
        *self = Voice { wave: all, at: 0 };
    }

    fn next(&mut self) -> f32 {
        let s = self.wave.get(self.at).copied().unwrap_or(0.0);
        self.at += 1;
        s
    }
}

/// An open output.
struct Output {
    rate: u32,
    waves: Sender<Vec<f32>>,
    /// The stream reported an error, so the next sound opens a new one.
    broken: Arc<AtomicBool>,
    opened: Instant,
    used: Instant,
    /// Which device it is.
    id: Option<String>,
    _stream: cpal::Stream,
}

impl Output {
    /// The device that the system plays on now.
    fn id() -> Option<String> {
        Some(cpal::default_host().default_output_device()?.id().ok()?.to_string())
    }

    fn open() -> Option<Output> {
        let dev = cpal::default_host().default_output_device()?;
        let cfg = dev.default_output_config().ok()?;
        let (waves, rx) = mpsc::channel();
        let broken = Arc::new(AtomicBool::new(false));
        let stream = match cfg.sample_format() {
            SampleFormat::F32 => build::<f32>(&dev, &cfg, rx, broken.clone()),
            SampleFormat::I16 => build::<i16>(&dev, &cfg, rx, broken.clone()),
            SampleFormat::U16 => build::<u16>(&dev, &cfg, rx, broken.clone()),
            SampleFormat::I32 => build::<i32>(&dev, &cfg, rx, broken.clone()),
            _ => None,
        }?;
        stream.play().ok()?;
        Some(Output { rate: cfg.sample_rate(), waves, broken, opened: Instant::now(), used: Instant::now(), id: dev.id().ok().map(|i| i.to_string()), _stream: stream })
    }

    fn play(&mut self, set: Set, sound: Sound) {
        let wait = WAKING.saturating_sub(self.opened.elapsed()).as_secs_f32();
        let mut wave = vec![0.0; (self.rate as f32 * wait) as usize];
        wave.extend(samples(set, sound, self.rate));
        _ = self.waves.send(wave);
    }
}

fn build<T: SizedSample + FromSample<f32>>(
    dev: &cpal::Device,
    cfg: &cpal::SupportedStreamConfig,
    waves: Receiver<Vec<f32>>,
    broken: Arc<AtomicBool>,
) -> Option<cpal::Stream> {
    let ch = cfg.channels().max(1) as usize;
    let fade = (cfg.sample_rate() as f32 * FADE) as usize;
    let mut voice = Voice::default();
    dev.build_output_stream(
        cfg.config(),
        move |data: &mut [T], _: &_| {
            for wave in waves.try_iter() {
                voice.then(wave, fade);
            }
            for frame in data.chunks_mut(ch) {
                let s = voice.next();
                // The front pair only: the rest of a surround set stays quiet.
                for (i, out) in frame.iter_mut().enumerate() {
                    *out = T::from_sample(if i < 2 { s } else { 0.0 });
                }
            }
        },
        move |e| {
            broken.store(true, Relaxed);
            eprintln!("audio stream: {e}");
        },
        None,
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_sound_cuts_the_old_one_softly() {
        let mut v = Voice::default();
        v.then(vec![0.2; 10], 4);
        assert_eq!([v.next(), v.next()], [0.2, 0.2]);
        v.then(vec![0.1; 2], 4);
        let out: Vec<f32> = (0..8).map(|_| v.next()).collect();
        assert!(out[..4].windows(2).all(|w| w[1] < w[0]) && out[3] == 0.0, "{out:?}");
        assert_eq!(out[4..], [0.1, 0.1, 0.0, 0.0]);
        // After the end there is nothing left to cut off.
        v.then(vec![0.1], 4);
        assert_eq!(v.next(), 0.1);
    }
}
