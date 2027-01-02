//! Records a conversation: opens both streams, keeps them open when a device changes, and hands out the lines.
//!
//! Two threads of its own. One holds the streams, which only pass on sound and the time it came, and puts both sides on
//! one clock. The other writes it down: that takes a while, and the sound mustn't wait for it. Nothing is stored.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use cpal::traits::DeviceTrait;

use super::mix::Mix;
use super::sound::Computer;
use super::{Line, Listener, RATE, Who};
use crate::audio;
use crate::tr::{fill, tr};

/// How often the devices are looked at, as headphones come and go.
const LOOK: Duration = Duration::from_secs(2);
/// How often `Event::Now` is sent.
const TELL: Duration = Duration::from_millis(200);

pub enum Event {
    Line(Line),
    /// Several times a second: seconds recorded, how loud each side is, and whether the others are silent for long.
    Now { secs: f32, levels: [f32; 2], others_quiet: bool },
    /// Recording goes on, but the user should know. In their language.
    Problem(String),
    /// The last line was handed out. With a problem, if that ended it.
    Ended(f32, Option<String>),
}

/// What the thread with the streams is told.
enum Msg {
    /// One side's sound, its rate, and when it came.
    Sound(Who, Vec<f32>, u32, Instant),
    Pause(bool, Instant),
    Finish,
}

/// What goes on to be written down.
enum Piece {
    /// Both sides, the same stretch of time.
    Sound(Vec<f32>, Vec<f32>),
    /// What is being said ends here.
    Pause,
    End,
}

/// A conversation being recorded. Dropping it ends it, as `finish` does.
pub struct Recording {
    to: Sender<Msg>,
}

impl Recording {
    /// `langs`: the codes to choose from, or one. `mic`: as in the settings. `echo`: take the others out of the microphone.
    pub fn start(langs: Vec<String>, mic: Option<String>, echo: bool, events: Sender<Event>) -> Result<Recording, String> {
        let (to, msgs) = channel();
        let (out, pieces) = channel();
        let (opened, open) = channel();
        let (callbacks, now) = (to.clone(), events.clone());
        std::thread::spawn(move || capture(mic, callbacks, msgs, now, out, opened));
        open.recv().map_err(|_| tr("Recording stopped unexpectedly").to_string())??;
        // The models load while the sound already waits for them.
        let stop = to.clone();
        std::thread::spawn(move || write(langs, echo, pieces, events, stop));
        Ok(Recording { to })
    }

    /// A pause closes the microphone too, so that the system doesn't show it as open.
    pub fn pause(&self, on: bool) {
        _ = self.to.send(Msg::Pause(on, Instant::now()));
    }

    /// Stops listening at once. What was said already still comes, and then `Event::Ended`.
    pub fn finish(&self) {
        _ = self.to.send(Msg::Finish);
    }
}

impl Drop for Recording {
    fn drop(&mut self) {
        self.finish();
    }
}

/// One side's stream.
#[derive(Default)]
struct Input {
    /// With the id of its device.
    stream: Option<(Option<String>, cpal::Stream)>,
    /// Set by a stream that can't go on.
    broken: Arc<AtomicBool>,
    /// The problem the user was told of, so as not to repeat it.
    told: Option<String>,
}

impl Input {
    /// Opens the device `want`, unless it's the one that is open and well.
    fn keep(
        &mut self,
        want: Option<String>,
        events: &Sender<Event>,
        text: &str,
        open: impl FnOnce(Arc<AtomicBool>) -> Result<cpal::Stream, String>,
    ) -> Result<(), String> {
        if !self.broken.load(Relaxed) && self.stream.as_ref().is_some_and(|s| s.0 == want) {
            return Ok(());
        }
        // The old one first: a device may not take two.
        self.stream = None;
        self.broken = Arc::default();
        match open(self.broken.clone()) {
            Ok(s) => {
                self.stream = Some((want, s));
                self.told = None;
                Ok(())
            }
            Err(e) => {
                let problem = fill(text, &[("error", &e)]);
                if self.told.as_ref() != Some(&problem) {
                    _ = events.send(Event::Problem(problem.clone()));
                    self.told = Some(problem.clone());
                }
                Err(problem)
            }
        }
    }
}

fn failed(broken: Arc<AtomicBool>) -> impl FnMut(cpal::Error) + Send + 'static {
    use cpal::ErrorKind::{DeviceChanged, RealtimeDenied, Xrun};
    move |e| {
        // An overrun is a small gap, and the stream goes on; so it does when the system moves it to another device.
        if !matches!(e.kind(), Xrun | RealtimeDenied | DeviceChanged) && !broken.swap(true, Relaxed) {
            eprintln!("audio stream: {e}");
        }
    }
}

fn open_mic(mic: Option<&str>, to: Sender<Msg>, broken: Arc<AtomicBool>) -> Result<cpal::Stream, String> {
    let dev = audio::microphone(mic)?;
    let cfg = dev.default_input_config().map_err(|e| e.to_string())?;
    let rate = cfg.sample_rate();
    let heard = move |x: &[f32]| _ = to.send(Msg::Sound(Who::Me, x.to_vec(), rate, Instant::now()));
    audio::listen_with(&dev, cfg.config(), cfg.sample_format(), heard, failed(broken))
}

/// Opens what isn't open, or not the right device anymore. An error if neither side can be heard.
fn look(inputs: &mut [Input; 2], computer: &mut Computer, mic: Option<&str>, to: &Sender<Msg>, events: &Sender<Event>) -> Result<(), String> {
    let [me, others] = inputs;
    let want = audio::microphone(mic).ok().and_then(|d| d.id().ok()).map(|i| i.to_string());
    let a = me.keep(want, events, "Microphone: {error}", |broken| open_mic(mic, to.clone(), broken));
    let want = computer.id();
    let b = others.keep(want, events, "Computer sound: {error}", |broken| {
        let to = to.clone();
        let heard = move |x: &[f32], rate| _ = to.send(Msg::Sound(Who::Others, x.to_vec(), rate, Instant::now()));
        computer.open(heard, failed(broken)).map(|s| s.0)
    });
    match (a, b) {
        (Err(e), Err(_)) => Err(e),
        _ => Ok(()),
    }
}

/// The thread with the streams, until `Finish`.
fn capture(
    mic: Option<String>,
    to: Sender<Msg>,
    msgs: Receiver<Msg>,
    events: Sender<Event>,
    out: Sender<Piece>,
    opened: Sender<Result<(), String>>,
) {
    let began = Instant::now();
    let at = |t: Instant| t.saturating_duration_since(began).as_secs_f64();
    let mut mix = Mix::new();
    let mut inputs: [Input; 2] = Default::default();
    let mut computer = Computer::default();
    let first = look(&mut inputs, &mut computer, mic.as_deref(), &to, &events);
    let none = first.is_err();
    _ = opened.send(first);
    if none {
        return;
    }
    let (mut next_look, mut next_tell) = (Instant::now() + LOOK, Instant::now());
    let mut paused = false;
    'recording: loop {
        let mut msg = msgs.recv_timeout(next_tell.saturating_duration_since(Instant::now())).ok();
        // Everything that waits comes before the clock is looked at.
        while let Some(m) = msg {
            match m {
                Msg::Sound(who, x, rate, t) => mix.add(who, &x, rate, at(t)),
                Msg::Pause(true, t) => {
                    mix.pause(at(t));
                    inputs = Default::default();
                    paused = true;
                    let (me, others) = mix.rest(at(t));
                    _ = out.send(Piece::Sound(me, others));
                    _ = out.send(Piece::Pause);
                }
                Msg::Pause(false, t) => {
                    mix.resume(at(t));
                    paused = false;
                    next_look = Instant::now();
                }
                Msg::Finish => break 'recording,
            }
            msg = msgs.try_recv().ok();
        }
        let now = at(Instant::now());
        let (me, others) = mix.take(now);
        // Nobody writes it down anymore.
        if !me.is_empty() && out.send(Piece::Sound(me, others)).is_err() {
            return;
        }
        if !paused && Instant::now() >= next_look {
            _ = look(&mut inputs, &mut computer, mic.as_deref(), &to, &events);
            next_look = Instant::now() + LOOK;
        }
        if Instant::now() >= next_tell {
            let now = at(Instant::now());
            _ = events.send(Event::Now { secs: mix.secs(now), levels: mix.levels(now), others_quiet: mix.others_quiet(now) });
            next_tell = Instant::now() + TELL;
        }
    }
    drop(inputs);
    let (me, others) = mix.rest(at(Instant::now()));
    _ = out.send(Piece::Sound(me, others));
    _ = out.send(Piece::End);
}

/// The thread that writes it down. It alone says `Ended`, whatever happens.
fn write(langs: Vec<String>, echo: bool, pieces: Receiver<Piece>, events: Sender<Event>, stop: Sender<Msg>) {
    let mut samples = 0;
    let done = catch_unwind(AssertUnwindSafe(|| listen(&langs, echo, &pieces, &events, &mut samples)));
    let problem = done.unwrap_or_else(|_| Err(tr("The conversation couldn't be written down").to_string())).err();
    if problem.is_some() {
        _ = stop.send(Msg::Finish);
        // Until the streams are closed, so that nothing comes after `Ended`.
        pieces.iter().for_each(drop);
    }
    _ = events.send(Event::Ended(samples as f32 / RATE as f32, problem));
}

fn listen(langs: &[String], echo: bool, pieces: &Receiver<Piece>, events: &Sender<Event>, samples: &mut usize) -> Result<(), String> {
    let mut listener = Listener::new(langs, echo)?;
    for piece in pieces {
        let end = matches!(piece, Piece::End);
        match piece {
            Piece::Sound(me, others) => {
                *samples += me.len();
                listener.push(&me, &others);
            }
            Piece::Pause | Piece::End => listener.finish(),
        }
        while let Some(line) = listener.next_line() {
            _ = events.send(Event::Line(line?));
        }
        if end {
            return Ok(());
        }
    }
    Err(tr("Recording stopped unexpectedly").to_string())
}
