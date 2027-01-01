//! The words at an edge of the screen: no frame, just a soft gradient behind them, and a short line below that moves
//! with the voice, with the language and the key held beside it. The newest line is the larger one, and its last word
//! stays dim while it may still change; the lines before it move up, dim and disappear. The colors, the place, the
//! size and what of this is shown at all are the user's: see `look`. While a service rewrites, the line is a spark,
//! and once the text is typed it turns into a check mark, which draws all the rest into itself: see `signs`.
//!
//! It's drawn here, the same for every system, on a thread of its own so that neither the keys nor the recognition
//! wait for it. The system only turns lines into pictures and puts the result on screen (`Screen`).

mod card;
mod draw;
mod lines;
mod paint;
pub mod signs;

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub use lines::within;
use lines::*;

use crate::audio;
use crate::look::{self, Look};
use crate::settings;

#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    /// Waiting for the first words.
    Listening,
    /// Showing the words so far.
    Live,
    /// The key is up, the text isn't ready yet.
    Working,
    /// An AI service is at work on the text.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Ai,
    Problem,
}

/// A line of text as coverage: 0 is empty, 255 is full.
#[derive(Default)]
pub struct Mask {
    pub w: usize,
    pub h: usize,
    pub alpha: Vec<u8>,
}

#[derive(Clone, Copy)]
pub struct Place {
    /// Pixels per unit; 1 at 96 dpi.
    pub scale: f32,
    /// Of the screen's usable part, in pixels.
    pub width: f32,
    /// Whether the picture can be see-through. If not, the background is solid, with hard edges.
    pub glass: bool,
}

/// A finished picture: blue, green, red and alpha, with the colors already multiplied by alpha.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
    /// How far the background reaches beyond the contents: left, above, right and below.
    pub edges: [usize; 4],
    /// Of the corners, for systems that have to cut the shape out.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub radius: f32,
    /// Of `look::PLACES`, as chosen when the label appeared: the background was made for it.
    pub place: usize,
}

/// Where the picture's top left corner goes. `area` is the usable part of the screen: left,
/// top, width and height.
pub fn position(area: [i32; 4], f: &Frame, scale: f32) -> (i32, i32) {
    let place = f.place;
    let [x, y, w, h] = area;
    let gap = (GAP * scale).round() as i32;
    let [left, above, right, below] = f.edges.map(|e| e as i32);
    let (fw, fh) = (f.w as i32, f.h as i32);
    // It's the words that keep their distance; the background around them may reach further, or less far.
    let x = match place % 3 {
        0 => x + gap - left,
        2 => x + w - gap - (fw - right),
        _ => x + (w - fw) / 2,
    };
    (x, if place < 3 { y + gap - above } else { y + h - gap - (fh - below) })
}

pub trait Screen {
    const FPS: u32;
    /// Finds the screen the user is working on. Called whenever the text changes.
    fn place(&mut self) -> Place;
    /// The same for the screen with the tray, and whether that is at the top.
    fn tray(&mut self) -> (Place, bool) {
        (self.place(), false)
    }
    /// How wide a line of text is.
    fn width(&mut self, text: &str, scale: f32) -> f32;
    fn line(&mut self, text: &str, scale: f32) -> Mask;
    fn show(&mut self, frame: &Frame);
    fn hide(&mut self);
}

enum Message {
    /// The mood, the text, and the parts of it to color.
    Text(Mood, String, Vec<Range<usize>>),
    /// A card by the tray icon, with a title and a note. It goes by itself.
    Card(String, String),
    /// The text is typed.
    Done,
    Hide,
}

static LABEL: OnceLock<Sender<Message>> = OnceLock::new();
/// What is shown at the two ends of the wave: the language, and the key that is held.
static TAGS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
/// The system's animations are off.
static STILL: AtomicBool = AtomicBool::new(false);

/// Sets what the next label shows beside the wave.
pub fn tags(language: &str, key: &str) {
    *TAGS.lock().unwrap_or_else(|e| e.into_inner()) = (language.into(), key.into());
}

/// Starts the label's thread. `screen` is called on it.
pub fn start<S: Screen>(screen: impl FnOnce() -> Result<S, String> + Send + 'static) {
    let (tx, rx) = channel();
    _ = LABEL.set(tx);
    std::thread::spawn(move || match screen() {
        Ok(s) => run(s, rx),
        Err(e) => eprintln!("label: {e}"),
    });
}

pub fn show(mood: Mood, text: &str) {
    _ = LABEL.get().map(|l| l.send(Message::Text(mood, text.into(), Vec::new())));
}

/// The words so far, with the parts that will be followed, not typed, in the accent color. `marks` are bytes of `text`, in order:
/// see `text::commands_in`.
pub fn show_live(text: &str, marks: Vec<Range<usize>>) {
    _ = LABEL.get().map(|l| l.send(Message::Text(Mood::Live, text.into(), marks)));
}

/// Shows for a moment a card by the tray icon. While the words are on screen, it waits until they are gone; a
/// dictation takes its place.
pub fn hello(title: &str, note: &str) {
    _ = LABEL.get().map(|l| l.send(Message::Card(title.into(), note.into())));
}

/// The text is typed: the wave or the spark turns into a check mark, which goes by itself. Without a wave, the label
/// just hides.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn done() {
    _ = LABEL.get().map(|l| l.send(Message::Done));
}

/// Takes the label off the screen at once, with no check mark: for what was cancelled.
pub fn hide() {
    _ = LABEL.get().map(|l| l.send(Message::Hide));
}

/// For when the system's animations are off: everything appears at once, and the spark doesn't move.
pub fn still(on: bool) {
    STILL.store(on, Ordering::Relaxed);
}

fn run<S: Screen>(mut screen: S, rx: Receiver<Message>) {
    let mut label = Label::default();
    let mut card: Option<card::Card> = None;
    // A card that came while the words were on screen.
    let mut waiting: Option<(String, String)> = None;
    let mut last = Instant::now();
    loop {
        // Nothing runs while the label is hidden.
        let first = if label.idle() && card.is_none() {
            let Ok(m) = rx.recv() else { return };
            last = Instant::now();
            Some(m)
        } else {
            None
        };
        label.still = STILL.load(Ordering::Relaxed);
        let mut messages = first.into_iter().chain(rx.try_iter()).peekable();
        while let Some(message) = messages.next() {
            match message {
                // Only the latest text matters, and laying one out takes a while.
                Message::Text(..) if matches!(messages.peek(), Some(Message::Text(..))) => {}
                Message::Text(mood, text, marks) => {
                    card = None;
                    label.set(&mut screen, &settings::get().look, mood, &text, &marks);
                }
                Message::Card(title, note) => waiting = Some((title, note)),
                Message::Done => label.finish(),
                Message::Hide => (label.leaving, card) = (true, None),
            }
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().min(0.1);
        last = now;
        label.step(dt, audio::level());
        if card.as_mut().is_some_and(|c| !c.step(dt)) {
            card = None;
        }
        if label.idle() {
            if let Some((title, note)) = waiting.take() {
                let mut new = card::Card::new(&mut screen, &settings::get().look, &title, &note);
                new.still = label.still;
                card = Some(new);
            }
        }
        if let Some(c) = &card {
            screen.show(&c.draw());
        } else if label.idle() {
            screen.hide();
            continue;
        } else {
            screen.show(&label.draw());
        }
        std::thread::sleep(Duration::from_secs(1).div_f32(S::FPS as f32).saturating_sub(now.elapsed()));
    }
}

/// The label as it looks once all of it is there, for the settings page. `screen` only measures: its `show` isn't
/// called. `tags` are the language and the key beside the wave, and the wave moves as `time` does, in seconds.
pub fn preview(screen: &mut impl Screen, look: &Look, text: &str, marks: &[Range<usize>], tags: [&str; 2], time: f32) -> Frame {
    let mut label = Label::default();
    label.set(screen, look, Mood::Live, text, marks);
    let scale = label.unit(screen.place());
    label.tag(screen, scale, tags);
    // The last moments are lived through, so that it has faded in and the wave has a voice behind it.
    label.time = time - PREVIEW;
    for _ in 0..(PREVIEW / PREVIEW_STEP) as usize {
        label.step(PREVIEW_STEP, voice(label.time));
    }
    label.draw()
}

/// A made-up loudness.
fn voice(time: f32) -> f32 {
    (0.55 + 0.25 * (time * 7.3).sin() + 0.2 * (time * 2.9).sin()).clamp(0.0, 1.0)
}

/// How long a preview has been on screen, and in what steps; exact in binary, so the same time gives the same picture.
const PREVIEW: f32 = 2.0;
const PREVIEW_STEP: f32 = 1.0 / 64.0;
/// Seconds to appear and to disappear.
const FADE: f32 = 0.16;
/// How far it rises as it appears, in units, and for how many seconds.
const RISE: f32 = 10.0;
const RISING: f32 = 0.26;
/// Seconds for the wave to turn into the spark or the check mark.
const TURNING: f32 = 0.3;
/// Seconds for the check mark to draw everything else into itself, and how long it then stays. `controller::flow` counts
/// on all of it, with FADE, being over within a second.
const PULL: f32 = 0.4;
const HELD: f32 = 0.42;
/// How far the background still reaches around the check mark: a cloud, and half of a box with the radius of its corners.
const HALO: f32 = 46.0;
const TILE: [f32; 2] = [22.0, 14.0];
// In units of 1/96 inch, at the usual size.
const TEXT_WIDTH: f32 = 640.0;
/// A narrow screen takes from the background before it makes the lines shorter than this.
const NARROW: f32 = 240.0;
const LINE: f32 = 28.0;
/// How much smaller the lines before the newest are.
const SMALL: f32 = 0.82;
/// How bright the second line from the bottom is, and the third.
const OLDER: [f32; 2] = [0.55, 0.45];
/// How bright the last word is while it may still change.
const UNSURE: f32 = 0.6;
/// On a light background dim words are lost sooner, so none is dimmed this far.
const LIGHT: f32 = 0.76;
/// The part below the text that the wave has for itself.
const WAVE: f32 = 34.0;
/// How much closer to the wave the newest line sits.
const CLOSER: f32 = 4.0;
/// Half the wave's length, at most.
const WAVE_HALF: f32 = 120.0;
/// The size of the language and the key beside the wave, against the text.
const TAG: f32 = 0.68;
/// From the words to the edge of the screen, or of the part that the taskbar leaves free. The size of the words doesn't
/// change it.
const GAP: f32 = 36.0;
/// How far the gradient reaches beyond the contents: at the sides, above, and below. Towards an edge of the screen that
/// the words are at, it reaches that edge.
const SOFT: [f32; 3] = [170.0, 110.0, 110.0];
/// The same as SOFT for a background that can't be see-through.
const HARD: [f32; 3] = [22.0, 12.0, 0.0];
/// And for a box that was asked for.
const BOX: [f32; 3] = [22.0, 12.0, 12.0];
/// Of a box's corners.
const RADIUS: f32 = 20.0;
/// Seconds a sound takes from the middle of the wave to its ends.
const TRAVEL: f32 = 0.55;
/// Loudness is remembered this many times a second.
const RATE: f32 = 60.0;

/// How much of a turn is done after `time` seconds: fast at first, and settling.
fn eased(time: f32) -> f32 {
    1.0 - (1.0 - (time / TURNING).clamp(0.0, 1.0)).powi(3)
}

/// A line on screen.
struct Row {
    text: String,
    mask: Mask,
    /// Whether it was drawn at the newest line's size.
    big: bool,
    /// How wide the text is up to its last word.
    settled: f32,
    /// The parts to color, as bytes of the text, and where they are on screen.
    marks: Vec<Range<usize>>,
    colored: Vec<(f32, f32)>,
    /// Glides to the text's width, so that new words push the others aside smoothly.
    width: f32,
    opacity: f32,
}

#[derive(Default)]
struct Label {
    /// As it was when the label appeared.
    look: Look,
    place: Option<Place>,
    mood: Option<Mood>,
    lines: Lines,
    /// The latest lines, by number.
    rows: BTreeMap<usize, Row>,
    /// The number of the line at the bottom; in between while the lines move up.
    bottom: f32,
    /// How wide the lines can be. The background always has this width, however short the text is.
    width: f32,
    /// How many lines the background covers.
    height: f32,
    opacity: f32,
    leaving: bool,
    time: f32,
    level: f32,
    /// The loudness of the last moments, the newest first.
    heard: VecDeque<f32>,
    owed: f32,
    /// The finished background, and the size it was made for.
    back: ([usize; 2], Vec<u8>),
    /// The language and the key, beside the wave.
    tags: [Mask; 2],
    /// Seconds since it appeared, and since a service began its work.
    age: f32,
    turned: f32,
    /// Seconds since the text was typed. The wave and the spark stop there, and turn into the check mark.
    done: Option<f32>,
    /// Nothing is animated.
    still: bool,
}

impl Label {
    fn idle(&self) -> bool {
        self.mood.is_none() || (self.leaving && self.opacity <= 0.0)
    }

    /// Pixels per unit of what is shown, with the size the user chose.
    fn unit(&self, place: Place) -> f32 {
        place.scale * look::SIZES.get(self.look.size).unwrap_or(&1.0)
    }

    fn most(&self) -> usize {
        self.look.lines.clamp(1, 3)
    }

    /// Whether there is anything below the words.
    fn bar(&self) -> bool {
        self.look.wave || self.tags.iter().any(|t| t.w > 0)
    }

    /// How wide the lines can be, and how far the background reaches: left, above, right and below the contents.
    fn measure(&self, place: Place) -> (f32, [f32; 4]) {
        let (s, gap) = (self.unit(place), (GAP * place.scale).round());
        let soft = !self.look.solid && place.glass;
        let [far, above, below] = if self.look.solid { BOX } else if place.glass { SOFT } else { HARD }.map(|v| (v * s).round());
        let (top, column) = (self.look.place < 3, self.look.place % 3);
        // A cloud reaches the edge of the screen that it grows from, and no further.
        let near = if soft && column != 1 { gap } else { far };
        let taken = if column == 1 { far } else { near.max(gap) };
        let narrow = (NARROW * s).min(place.width - 2.0 * gap);
        let width = (TEXT_WIDTH * s).min(place.width - taken - far).max(narrow).max(80.0).round();
        let (near, far) = if column == 1 {
            let side = far.min((place.width - width) / 2.0).max(0.0).floor();
            (side, side)
        } else {
            (near, far.min(place.width - taken - width).max(0.0).floor())
        };
        let (left, right) = if column == 2 { (far, near) } else { (near, far) };
        let (above, below) = match (soft, top) {
            (true, true) => (gap, below),
            (true, false) => (above, gap),
            _ => (above, below),
        };
        (width, [left, above, right, below])
    }

    /// The text is typed.
    fn finish(&mut self) {
        if self.idle() || self.leaving {
            return;
        }
        if self.look.wave {
            self.done.get_or_insert(0.0);
        } else {
            self.leaving = true;
        }
    }

    /// How much of the way from the wave to the spark is done.
    fn sparked(&self) -> f32 {
        if self.mood != Some(Mood::Ai) || !self.look.wave {
            0.0
        } else if self.still {
            1.0
        } else {
            eased(self.turned)
        }
    }

    /// And from either of them to the check mark.
    fn checked(&self) -> f32 {
        self.done.map_or(0.0, |t| if self.still { 1.0 } else { eased(t) })
    }

    /// How far the words, what is beside the wave, and the background have been drawn into the check mark: slowly at
    /// first, then faster. Without motion they are just gone.
    fn pulled(&self) -> f32 {
        self.done.filter(|_| !self.still).map_or(0.0, |t| (t / PULL).clamp(0.0, 1.0).powf(2.2))
    }

    /// The check mark swells a little as it takes them in.
    fn swell(&self) -> f32 {
        let x = self.done.filter(|_| !self.still).map_or(0.0, |t| ((t - PULL + 0.1) / 0.24).clamp(0.0, 1.0));
        1.0 + 0.16 * (std::f32::consts::PI * x).sin()
    }

    fn set(&mut self, screen: &mut impl Screen, look: &Look, mood: Mood, text: &str, marks: &[Range<usize>]) {
        let place = screen.place();
        let gone = self.idle();
        // A new dictation takes the place of the check mark at once, and nothing is left of it after it has gone.
        let checked = self.done.take().is_some();
        let fresh = gone || checked;
        // Read only now, so that nothing changes its look while it's on screen.
        if fresh {
            self.look = look.clone();
            self.back = Default::default();
        }
        let s = self.unit(place);
        let moved = self.place.is_none_or(|p| p.scale != place.scale || p.width != place.width || p.glass != place.glass);
        if fresh || moved || self.mood != Some(mood) {
            self.lines = Lines::default();
            self.rows.clear();
        }
        let jump = self.rows.is_empty();
        let width = self.measure(place).0;
        self.width = width;
        self.lines.set(text, |t| screen.width(t, s) <= width);
        if fresh || self.mood != Some(mood) {
            self.turned = 0.0;
        }
        if fresh || moved || self.mood != Some(mood) {
            // Nothing goes beside the spark. What was there stays in place while it fades.
            if mood != Mood::Ai || !self.look.wave {
                let (language, key) = TAGS.lock().unwrap_or_else(|e| e.into_inner()).clone();
                self.tag(screen, s, [&language, &key]);
            } else if fresh {
                self.tags = Default::default();
            }
        }

        // One more than can be seen, for while they move.
        let count = self.lines.ends.len();
        let first = count.saturating_sub(self.most() + 1);
        self.rows.retain(|i, _| (first..count).contains(i));
        for i in first..count {
            let text = self.lines.line(i);
            let big = i + 1 == count;
            let size = if big { s } else { s * SMALL };
            // Only the newest line's last word is still unsure, and only while words come in.
            let settled = match text.rfind(' ') {
                Some(at) if big && mood == Mood::Live => screen.width(&text[..at], size),
                _ => f32::MAX,
            };
            let marks = within(marks, self.lines.range(i));
            // The color may change while the text stays.
            let same = self.rows.get(&i).is_some_and(|r| r.text == text && r.big == big);
            if let Some(r) = self.rows.get_mut(&i).filter(|_| same) {
                r.settled = settled;
                if r.marks != marks {
                    (r.colored, r.marks) = (spans(screen, text, &marks, size), marks);
                }
                continue;
            }
            let (mask, colored) = (screen.line(text, size), spans(screen, text, &marks, size));
            match self.rows.get_mut(&i) {
                Some(r) => {
                    // A line that changes size takes its new width at once, or it would seem to shrink into place.
                    if r.big != big {
                        r.width = mask.w as f32;
                    }
                    (r.text, r.mask, r.big, r.settled, r.marks, r.colored) = (text.into(), mask, big, settled, marks, colored);
                }
                None => {
                    self.rows.insert(i, Row { text: text.into(), width: mask.w as f32, mask, big, settled, marks, colored, opacity: 0.0 });
                }
            }
        }
        (self.place, self.mood, self.leaving) = (Some(place), Some(mood), false);
        if jump {
            self.bottom = count.max(1) as f32 - 1.0;
        }
        if fresh || moved {
            self.height = self.wanted_height();
        }
        if fresh {
            self.level = 0.0;
            self.heard.clear();
        }
        // Over a check mark it's there already.
        if gone {
            (self.opacity, self.age) = (0.0, 0.0);
        }
    }

    /// Draws what goes beside the wave.
    fn tag(&mut self, screen: &mut impl Screen, scale: f32, tags: [&str; 2]) {
        let (s, shown) = (scale * TAG, self.look.tags);
        self.tags = tags.map(|t| if t.is_empty() || !shown { Mask::default() } else { screen.line(t, s) });
    }

    fn wanted_height(&self) -> f32 {
        self.lines.ends.len().clamp(1, self.most()) as f32
    }

    fn step(&mut self, dt: f32, level: f32) {
        let Some(place) = self.place else { return };
        let glide = |now: &mut f32, to: f32, seconds: f32, end: f32| {
            *now += (to - *now) * (1.0 - (-dt / seconds).exp());
            if (to - *now).abs() < end {
                *now = to;
            }
        };
        let height = self.wanted_height();
        glide(&mut self.height, height, 0.10, 0.005);
        glide(&mut self.bottom, self.lines.ends.len().max(1) as f32 - 1.0, 0.10, 0.005);
        let still = self.still;
        for r in self.rows.values_mut() {
            glide(&mut r.width, r.mask.w as f32, 0.07, 0.3);
            r.opacity = if still { 1.0 } else { (r.opacity + dt / FADE).min(1.0) };
        }
        let fade = if place.glass && !still { dt / FADE } else { 1.0 };
        self.opacity = (self.opacity + if self.leaving { -fade } else { fade }).clamp(0.0, 1.0);
        self.age += dt;
        // The wave and the spark stand as they were, for the check mark to start from.
        if let Some(t) = &mut self.done {
            *t += dt;
            // Without motion, it's there from the first frame.
            self.leaving |= *t >= if still { HELD } else { PULL + HELD };
            return;
        }
        self.time += dt;
        self.turned += dt;

        let level = match self.mood {
            Some(Mood::Working | Mood::Ai) => 0.45 * (0.5 + 0.5 * (self.time * 11.0).sin()).powi(2),
            Some(Mood::Problem) => 0.0,
            _ => level,
        };
        // Quick to rise, slow to fall.
        let speed = if level > self.level { 0.025 } else { 0.10 };
        glide(&mut self.level, level, speed, 0.0);
        self.owed += dt * RATE;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            self.heard.push_front(self.level);
        }
        self.heard.truncate((TRAVEL * RATE) as usize + 2);
    }

    /// How loud it was a while ago: `ago` is 0 for now and 1 for the oldest that shows.
    fn heard(&self, ago: f32) -> f32 {
        let at = ago * TRAVEL * RATE;
        let get = |i: usize| self.heard.get(i).copied().unwrap_or(0.0);
        get(at as usize) + (get(at as usize + 1) - get(at as usize)) * at.fract()
    }
}

/// Shows every state for a moment, with a made-up voice. For checking how it looks.
#[cfg(not(target_os = "macos"))]
pub fn demo(text: &str) {
    let wait = |ms: u64| {
        for i in 0..ms / 30 {
            audio::set_level(0.25 * (i as f32 * 0.35).sin().abs() * (0.4 + 0.6 * (i as f32 * 0.07).sin().abs()));
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    hello("Hovirka is on", "Hold Right Ctrl to speak");
    wait(4300);
    show(Mood::Listening, "Listening · Ukrainian");
    wait(1500);
    let words: Vec<&str> = text.split(' ').collect();
    for n in 1..=words.len() {
        show(Mood::Live, &words[..n].join(" "));
        wait(130);
    }
    wait(700);
    // A request and a command change color.
    let asked = "Milk and bread, new line, eggs. Hovirka, make it friendlier";
    let marks: Vec<_> = ["new line", "Hovirka"].iter().filter_map(|p| asked.find(p)).collect();
    show_live(asked, vec![marks[0]..marks[0] + "new line".len(), marks[1]..asked.len()]);
    wait(2500);
    show(Mood::Working, "Transcribing…");
    wait(1300);
    show(Mood::Ai, "Rewriting with Claude…");
    wait(2000);
    done();
    wait(1200);
    show(Mood::Problem, "No speech heard");
    wait(1300);
    hide();
    wait(400);
}

#[cfg(test)]
mod tests;
