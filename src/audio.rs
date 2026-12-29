//! Microphone capture and conversion to the 16 kHz mono audio tinyasr needs.

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use crate::recog::Job;
use crate::settings;

pub enum Cmd {
    /// Listen in the language with this code.
    Start(String, Instant),
    Stop(Instant),
    Cancel,
}

/// Shorter holds are treated as an ordinary key press.
const MIN_HOLD: Duration = Duration::from_millis(300);
/// Keep listening briefly after release, so the last word isn't clipped.
const TAIL: Duration = Duration::from_millis(150);

static LEVEL: AtomicU32 = AtomicU32::new(0);

/// How loud the voice is right now, 0 to 1, for the label.
pub fn level() -> f32 {
    let rms = f32::from_bits(LEVEL.load(Relaxed));
    ((20.0 * rms.max(1e-6).log10() + 52.0) / 36.0).clamp(0.0, 1.0)
}

/// From the size of the sound waves (root mean square).
pub fn set_level(rms: f32) {
    LEVEL.store(rms.to_bits(), Relaxed);
}

/// Runs on its own thread. The microphone is open only while a key is held.
pub fn run(rx: Receiver<Cmd>, jobs: Sender<Job>) {
    let mut stream = None;
    let mut began = Instant::now();
    for cmd in rx {
        match cmd {
            Cmd::Start(lang, at) => {
                began = at;
                match open(jobs.clone(), lang) {
                    Ok(s) => stream = Some(s),
                    Err(e) => _ = jobs.send(Job::Error(format!("Microphone: {e}"))),
                }
            }
            Cmd::Stop(at) => {
                if let Some(s) = stream.take() {
                    let long_enough = at.duration_since(began) >= MIN_HOLD;
                    if long_enough {
                        std::thread::sleep(TAIL);
                    }
                    drop(s);
                    set_level(0.0);
                    _ = jobs.send(if long_enough { Job::End } else { Job::Abort });
                }
            }
            Cmd::Cancel => {
                if stream.take().is_some() {
                    _ = jobs.send(Job::Abort);
                }
            }
        }
    }
}

/// The connected microphones: id and name.
pub fn microphones() -> Vec<(String, String)> {
    let devices = cpal::default_host().input_devices().into_iter().flatten();
    devices.filter_map(|d| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_string()))).collect()
}

/// The chosen microphone, or the Windows default if it isn't connected.
fn microphone() -> Option<cpal::Device> {
    let host = cpal::default_host();
    let chosen = settings::get().mic.and_then(|id| host.device_by_id(&id.parse().ok()?));
    chosen.or_else(|| host.default_input_device())
}

/// Opens the microphone; sends `Job::Begin`, then audio as it arrives.
pub fn open(jobs: Sender<Job>, lang: String) -> Result<cpal::Stream, String> {
    let dev = microphone().ok_or("none found")?;
    let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
    _ = jobs.send(Job::Begin(lang));
    set_level(0.0);
    let s = match cfg.sample_format() {
        SampleFormat::F32 => build::<f32>(&dev, &cfg, jobs.clone()),
        SampleFormat::I16 => build::<i16>(&dev, &cfg, jobs.clone()),
        SampleFormat::I32 => build::<i32>(&dev, &cfg, jobs.clone()),
        f => Err(format!("unsupported sample format {f}")),
    }
    .and_then(|s| s.play().map(|_| s).map_err(|e| e.to_string()));
    if s.is_err() {
        _ = jobs.send(Job::Abort);
    }
    s
}

fn build<T: SizedSample>(dev: &cpal::Device, cfg: &cpal::SupportedStreamConfig, jobs: Sender<Job>) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    let ch = cfg.channels().max(1) as usize;
    let mut rs = Resampler::new(cfg.sample_rate());
    dev.build_input_stream(
        cfg.config(),
        move |data: &[T], _: &_| {
            let mono: Vec<f32> = data.chunks_exact(ch).map(|f| f.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / ch as f32).collect();
            set_level((mono.iter().map(|s| s * s).sum::<f32>() / mono.len().max(1) as f32).sqrt());
            _ = jobs.send(Job::Audio(rs.push(&mono)));
        },
        |e| eprintln!("audio stream: {e}"),
        None,
    )
    .map_err(|e| e.to_string())
}

/// Streaming windowed-sinc resampler to 16 kHz.
pub struct Resampler {
    step: f64, // input samples per output sample
    cutoff: f64,
    half: usize,
    buf: Vec<f32>,
    pos: f64, // next output's place in `buf`
}

impl Resampler {
    pub fn new(rate: u32) -> Resampler {
        let step = rate as f64 / 16_000.0;
        let half = (16.0 * step.max(1.0)).ceil() as usize;
        Resampler { step, cutoff: 0.92 / step.max(1.0), half, buf: vec![0.0; half], pos: half as f64 }
    }

    pub fn push(&mut self, x: &[f32]) -> Vec<f32> {
        if self.step == 1.0 {
            return x.to_vec();
        }
        self.buf.extend_from_slice(x);
        let mut out = Vec::new();
        while (self.pos as usize) + self.half < self.buf.len() {
            let c = self.pos as usize;
            let mut sum = 0.0;
            for i in c + 1 - self.half..=c + self.half {
                let d = i as f64 - self.pos;
                let a = std::f64::consts::PI * d;
                let sinc = if d.abs() < 1e-9 { self.cutoff } else { (a * self.cutoff).sin() / a };
                let window = 0.5 + 0.5 * (a / self.half as f64).cos();
                sum += self.buf[i] as f64 * sinc * window;
            }
            out.push(sum as f32);
            self.pos += self.step;
        }
        let drop = (self.pos as usize).saturating_sub(self.half).min(self.buf.len());
        self.buf.drain(..drop);
        self.pos -= drop as f64;
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms_after(rate: u32, hz: f64) -> (usize, f64) {
        let x: Vec<f32> = (0..rate).map(|i| (i as f64 * hz / rate as f64 * std::f64::consts::TAU).sin() as f32).collect();
        let mut r = Resampler::new(rate);
        let y: Vec<f32> = x.chunks(441).flat_map(|c| r.push(c)).collect();
        let mid = &y[1000..y.len() - 1000];
        (y.len(), (mid.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / mid.len() as f64).sqrt())
    }

    #[test]
    fn keeps_speech_and_removes_aliases() {
        for rate in [44_100, 48_000, 96_000] {
            let (n, rms) = rms_after(rate, 1000.0);
            assert!((15_900..=16_000).contains(&n), "{rate}: {n}");
            assert!((rms - 0.7071).abs() < 0.01, "{rate}: {rms}");
            assert!(rms_after(rate, 11_000.0).1 < 0.01, "{rate}: alias");
        }
    }

    #[test]
    fn upsamples_headset_audio() {
        let (n, rms) = rms_after(8_000, 1000.0);
        assert!((15_900..=16_000).contains(&n), "{n}");
        assert!((rms - 0.7071).abs() < 0.01, "{rms}");
    }
}
