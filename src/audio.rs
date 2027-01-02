//! Microphone capture and conversion to the 16 kHz mono audio tinyasr needs.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};

use crate::recog::Job;
use crate::settings;
use crate::tr::{fill, tr};

pub enum Cmd {
    /// Listen in the language with this code.
    Start(String, Instant),
    Stop(Instant),
    Cancel,
}

/// Shorter holds are treated as an ordinary key press.
const MIN_HOLD: Duration = Duration::from_millis(300);
/// Keep listening briefly after release, so the last word isn't clipped: until it has been quiet for `QUIET`,
/// but at least `MIN_TAIL`, because sound reaches us a little late, and at most `MAX_TAIL`.
const MIN_TAIL: Duration = Duration::from_millis(40);
const MAX_TAIL: Duration = Duration::from_millis(150);
/// Longer than the short silence inside a word, before a "t" or "k".
const QUIET: Duration = Duration::from_millis(100);

/// After the app's name a request may follow, and its last word decides: without it nothing is asked. So then it listens
/// until the user has really finished.
const ASKING_TAIL: Duration = Duration::from_millis(800);
/// Longer than the pause after the name.
const ASKING_QUIET: Duration = Duration::from_millis(250);

static ASKING: AtomicBool = AtomicBool::new(false);

/// Whether the app was just called by its name: see `ASKING_TAIL`.
pub fn expect_more(asking: bool) {
    ASKING.store(asking, Relaxed);
}

/// Whether to go on listening this long after the key was let go, when nobody has been speaking for `quiet`.
pub fn goes_on(after: Duration, quiet: Duration) -> bool {
    let (most, enough) = if ASKING.load(Relaxed) { (ASKING_TAIL, ASKING_QUIET) } else { (MAX_TAIL, QUIET) };
    after < most && (after < MIN_TAIL || quiet < enough)
}

static LEVEL: AtomicU32 = AtomicU32::new(0);

/// How loud the voice is right now, 0 to 1, for the label.
pub fn level() -> f32 {
    loudness(f32::from_bits(LEVEL.load(Relaxed)))
}

/// The same scale, 0 to 1, from the root mean square.
pub fn loudness(rms: f32) -> f32 {
    ((20.0 * rms.max(1e-6).log10() + 52.0) / 36.0).clamp(0.0, 1.0)
}

/// The size of the sound waves (root mean square).
pub fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// From the size of the sound waves (root mean square).
pub fn set_level(rms: f32) {
    LEVEL.store(rms.to_bits(), Relaxed);
}

static QUIET_MS: AtomicU32 = AtomicU32::new(0);

/// How long nobody has been speaking.
fn quiet_for() -> Duration {
    Duration::from_millis(QUIET_MS.load(Relaxed) as u64)
}

/// Notices silence: sound far below the loudest so far. With a noisy background it never does, which is safe.
struct Silence {
    /// Samples in 10 ms.
    block: usize,
    count: usize,
    sum: f32,
    loudest: f32,
    quiet_ms: u32,
}

impl Silence {
    fn new(rate: u32) -> Silence {
        Silence { block: (rate as usize / 100).max(1), count: 0, sum: 0.0, loudest: 0.0, quiet_ms: 0 }
    }

    /// Returns for how many milliseconds it has been quiet.
    fn push(&mut self, x: &[f32]) -> u32 {
        for s in x {
            self.sum += s * s;
            self.count += 1;
            if self.count == self.block {
                let rms = (self.sum / self.block as f32).sqrt();
                self.loudest = self.loudest.max(rms);
                self.quiet_ms = if rms < self.loudest * 0.03 { self.quiet_ms + 10 } else { 0 };
                (self.sum, self.count) = (0.0, 0);
            }
        }
        self.quiet_ms
    }
}

/// Runs on its own thread. The microphone is open only while a key is held.
pub fn run(rx: Receiver<Cmd>, jobs: Sender<Job>) {
    let mut stream = None;
    let mut began = Instant::now();
    let mut next = None;
    while let Some(cmd) = next.take().or_else(|| rx.recv().ok()) {
        match cmd {
            Cmd::Start(lang, at) => {
                began = at;
                match open(jobs.clone(), lang) {
                    Ok(s) => stream = Some(s),
                    Err(e) => _ = jobs.send(Job::Error(fill("Microphone: {error}", &[("error", &e)]))),
                }
            }
            Cmd::Stop(at) => {
                if let Some(s) = stream.take() {
                    let long_enough = at.duration_since(began) >= MIN_HOLD;
                    if long_enough {
                        while next.is_none() && goes_on(at.elapsed(), quiet_for()) {
                            // The next dictation doesn't wait for the end of this one.
                            match rx.recv_timeout(Duration::from_millis(5)) {
                                Ok(c) => next = Some(c),
                                Err(RecvTimeoutError::Timeout) => {}
                                Err(RecvTimeoutError::Disconnected) => break,
                            }
                        }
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

/// Where the microphones are. On Linux it's ALSA by name: cpal would take PulseAudio, which is there only for the sound
/// of the computer, and the saved microphone wouldn't be found in it.
pub fn host() -> cpal::Host {
    #[cfg(target_os = "linux")]
    if let Ok(alsa) = cpal::host_from_id(cpal::HostId::Alsa) {
        return alsa;
    }
    cpal::default_host()
}

/// The connected microphones: id and name.
pub fn microphones() -> Vec<(String, String)> {
    let devices = host().input_devices().into_iter().flatten();
    devices.filter_map(|d| Some((d.id().ok()?.to_string(), d.description().ok()?.name().to_string()))).collect()
}

/// The microphone with this id, or the system's if there is none or it isn't connected.
pub fn microphone(id: Option<&str>) -> Result<cpal::Device, String> {
    let host = host();
    let chosen = id.and_then(|id| host.device_by_id(&id.parse().ok()?));
    chosen.or_else(|| host.default_input_device()).ok_or_else(|| tr("none found").to_string())
}

/// Starts listening: `heard` gets the sound, one channel, -1 to 1. The microphone is open while the stream lives.
pub fn listen(dev: &cpal::Device, cfg: &cpal::SupportedStreamConfig, heard: impl FnMut(&[f32]) + Send + 'static) -> Result<cpal::Stream, String> {
    listen_with(dev, cfg.config(), cfg.sample_format(), heard, |e| eprintln!("audio stream: {e}"))
}

/// As `listen`, with the buffer chosen by the caller, who is also told what goes wrong with the stream.
pub fn listen_with(
    dev: &cpal::Device,
    cfg: cpal::StreamConfig,
    format: SampleFormat,
    heard: impl FnMut(&[f32]) + Send + 'static,
    failed: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String> {
    match format {
        SampleFormat::F32 => build::<f32>(dev, cfg, heard, failed),
        SampleFormat::I16 => build::<i16>(dev, cfg, heard, failed),
        SampleFormat::I32 => build::<i32>(dev, cfg, heard, failed),
        f => Err(fill("unsupported sample format {format}", &[("format", &f.to_string())])),
    }
    .and_then(|s| s.play().map(|_| s).map_err(|e| e.to_string()))
}

/// Opens the chosen microphone; sends `Job::Begin`, then audio as it arrives.
pub fn open(jobs: Sender<Job>, lang: String) -> Result<cpal::Stream, String> {
    let dev = microphone(settings::get().mic.as_deref())?;
    let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
    _ = jobs.send(Job::Begin(lang));
    set_level(0.0);
    QUIET_MS.store(0, Relaxed);
    let mut rs = Resampler::new(cfg.sample_rate());
    let mut silence = Silence::new(cfg.sample_rate());
    let audio = jobs.clone();
    let s = listen(&dev, &cfg, move |mono| {
        set_level(rms(mono));
        QUIET_MS.store(silence.push(mono), Relaxed);
        _ = audio.send(Job::Audio(rs.push(mono)));
    });
    if s.is_err() {
        _ = jobs.send(Job::Abort);
    }
    s
}

fn build<T: SizedSample>(
    dev: &cpal::Device,
    cfg: cpal::StreamConfig,
    mut heard: impl FnMut(&[f32]) + Send + 'static,
    failed: impl FnMut(cpal::Error) + Send + 'static,
) -> Result<cpal::Stream, String>
where
    f32: FromSample<T>,
{
    let ch = cfg.channels.max(1) as usize;
    dev.build_input_stream(
        cfg,
        move |data: &[T], _: &_| {
            let mono: Vec<f32> = data.chunks_exact(ch).map(|f| f.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / ch as f32).collect();
            heard(&mono);
        },
        failed,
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

    #[test]
    fn listens_until_a_request_is_over() {
        let ms = Duration::from_millis;
        let listens = |after, quiet| goes_on(ms(after), ms(quiet));
        assert!(listens(30, 500) && listens(140, 50));
        assert!(!listens(50, 100) && !listens(150, 0));
        expect_more(true);
        assert!(listens(50, 100) && listens(700, 200));
        assert!(!listens(300, 250) && !listens(800, 0));
        expect_more(false);
        assert!(!listens(150, 0));
    }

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
    fn notices_silence() {
        let sound = |ms: usize, size: f32| -> Vec<f32> { (0..ms * 48).map(|i| (i as f32 * 0.05).sin() * size).collect() };
        let mut s = Silence::new(48_000);
        assert_eq!(s.push(&sound(500, 0.3)), 0);
        assert_eq!(s.push(&sound(60, 0.02)), 0); // a soft last sound is still speech
        let quiet: Vec<u32> = sound(120, 0.001).chunks(441).map(|c| s.push(c)).collect();
        assert_eq!(quiet.last(), Some(&120));
        assert_eq!(s.push(&sound(10, 0.3)), 0);
        // Steady noise is never taken for silence.
        assert_eq!(Silence::new(16_000).push(&sound(1000, 0.05)), 0);
    }

    #[test]
    fn upsamples_headset_audio() {
        let (n, rms) = rms_after(8_000, 1000.0);
        assert!((15_900..=16_000).contains(&n), "{n}");
        assert!((rms - 0.7071).abs() < 0.01, "{rms}");
    }
}
