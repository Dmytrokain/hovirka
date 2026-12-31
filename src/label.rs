//! The words at an edge of the screen: no frame, just a soft gradient behind them, and a short line below that moves
//! with the voice, with the language and the key held beside it. The newest line is the larger one, and its last word
//! stays dim while it may still change; the lines before it move up, dim and disappear. The colors, the place, the
//! size and what of this is shown at all are the user's: see `look`. While a service rewrites, the line is a spark,
//! and once the text is typed it turns into a check mark, which draws all the rest into itself: see `signs`.
//!
//! It's drawn here, the same for every system, on a thread of its own so that neither the keys nor the recognition
//! wait for it. The system only turns lines into pictures and puts the result on screen (`Screen`).

mod card;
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
use paint::*;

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

/// The wave, which fades out at its ends, and what it is turning into. In pixels around its middle.
struct Stroke {
    points: signs::Line,
    /// How strong it is at each point.
    strength: [f32; signs::POINTS],
    color: Rgb,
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

    fn draw(&mut self) -> Frame {
        let place = self.place.unwrap();
        let s = self.unit(place);
        let theme = self.look.theme();
        let [back, text, pale] = [theme.back, theme.text, theme.pale].map(rgb);
        let accent = rgb(self.look.accent());
        let problem = self.mood == Some(Mood::Problem);
        let alarm = problem.then(|| rgb(self.look.problem_words()));
        let color = if problem { rgb(self.look.problem()) } else { accent };
        let (sparked, checked, pulled) = (self.sparked(), self.checked(), self.pulled());
        let light_theme = look::contrast(theme.back, [0; 3]) > look::contrast(theme.back, [255; 3]);
        let (older, dim) = if light_theme { ([LIGHT, LIGHT - 0.08], LIGHT) } else { (OLDER, UNSURE) };
        let (top_edge, column) = (self.look.place < 3, self.look.place % 3);
        let [e_left, above, e_right, below] = self.measure(place).1;
        let (rows, wide) = (self.height, self.width);
        let (under, closer) = if self.bar() { (WAVE, CLOSER) } else { (0.0, 0.0) };
        let tall = ((rows * LINE + under) * s).round();
        let (w, h) = ((e_left + wide + e_right) as usize, (above + tall + below) as usize);
        let floor = above + tall;

        if self.back.0 != [w, h] || self.back.1.is_empty() {
            let pixels = if self.look.solid || !place.glass {
                flat_box(w, h, back, if place.glass { RADIUS * s } else { 0.0 })
            } else {
                // In a corner all the words are on the solid part. In the middle, the ends of a third line would be
                // off the ellipse, so it widens as that line appears; for high contrast it's always that wide.
                let widen = if theme.id == "contrast" { 1.0 } else { (rows - 2.0).clamp(0.0, 1.0) };
                let (flat, right) = match column {
                    0 => (e_left + wide, Some(false)),
                    2 => (e_right + wide, Some(true)),
                    _ => (widen * wide / 2.0, None),
                };
                gradient(w, h, back, top_edge, flat, right)
            };
            self.back = ([w, h], pixels);
        }
        let mut px = self.back.1.clone();

        // The wave, between the language and the key: in the middle, or at the side the words are at.
        let gap = 12.0 * s;
        let [before, after] = [0, 1].map(|i| if self.tags[i].w > 0 { self.tags[i].w as f32 + gap } else { 0.0 });
        let half = if self.look.wave { (wide / 2.0).min(WAVE_HALF * s).min((wide - before - after) / 2.0).max(0.0) } else { 0.0 };
        let (lowest, highest) = (e_left + before + half, e_left + wide - after - half);
        let middle = match column {
            0 => lowest,
            2 => highest,
            _ => (w as f32 / 2.0).min(highest).max(lowest),
        };
        // Sounds start in the middle and travel to the ends.
        let axis = floor - WAVE * s * 0.42;
        if pulled > 0.0 && place.glass {
            if self.look.solid {
                shrink_box(&mut px, [w, h], [middle, axis], RADIUS * s, TILE.map(|v| v * s), pulled);
            } else {
                shrink_cloud(&mut px, [w, h], [middle, axis], HALO * s, pulled);
            }
        }
        let reach = 9.0 * s;
        let height = |x: f32| {
            if problem {
                return 0.0;
            }
            let ago = (x.abs() / half).min(1.0);
            let heard = (self.heard(ago) * 2.0 + self.heard((ago - 0.06).max(0.0)) + self.heard((ago + 0.06).min(1.0))) / 4.0;
            // Two waves of different lengths, so that it doesn't look mechanical.
            let shape = 0.72 * (x / s * 0.068 - self.time * 6.3).sin() + 0.28 * (x / s * 0.031 + self.time * 3.7).sin();
            shape * (0.05 + 0.95 * heard) * reach * smooth((1.0 - ago) * 1.6)
        };
        let ends = |dx: f32| smooth((1.0 - dx.abs() / half) * 2.5);
        let thick = 0.9 * s;
        if sparked > 0.0 || checked > 0.0 {
            // The same wave as a line through points, on its way to a sign.
            let wave: signs::Line = std::array::from_fn(|i| {
                let dx = half * (i as f32 / (signs::POINTS - 1) as f32 * 2.0 - 1.0);
                if half > 0.0 { [dx / s, height(dx) / s] } else { [0.0; 2] }
            });
            let ai = rgb(self.look.ai());
            let mut points = signs::between(&wave, &signs::spark(if self.still { 0.0 } else { self.time }), sparked);
            let mut from: Rgb = std::array::from_fn(|c| accent[c] + (ai[c] - accent[c]) * sparked);
            let part = if checked > 0.0 {
                points = signs::between(&points, &signs::check(), checked);
                from = std::array::from_fn(|c| from[c] + (accent[c] - from[c]) * checked);
                checked.max(sparked)
            } else {
                sparked
            };
            let strength = std::array::from_fn(|i| {
                let end = if half > 0.0 { ends(wave[i][0] * s) } else { 0.0 };
                end + (1.0 - end) * part
            });
            let size = s * self.swell();
            let line = Stroke { points: points.map(|p| p.map(|v| v * size)), strength, color: from };
            stroke(&mut px, [w, h], [middle, axis], thick, &line);
        } else {
            for x in (middle - half).max(0.0) as usize..((middle + half) as usize).min(w) {
                let dx = x as f32 + 0.5 - middle;
                let (y0, slope) = (height(dx), height(dx + 0.5) - height(dx - 0.5));
                let steep = (1.0 + slope * slope).sqrt();
                let span = (thick + 1.0) * steep;
                for y in (axis + y0 - span).max(0.0) as usize..((axis + y0 + span) as usize + 1).min(h) {
                    let d = (y as f32 + 0.5 - axis - y0).abs() / steep;
                    mix(&mut px[(y * w + x) * 4..][..4], color, (0.5 + thick - d).clamp(0.0, 1.0) * ends(dx));
                }
            }
        }
        // While it's drawn into the check mark, the rest is a picture of its own, which gets smaller.
        let mut apart = (pulled > 0.0).then(|| vec![0u8; w * h * 4]);
        let onto = apart.as_mut().unwrap_or(&mut px);
        let mut blend = |x: usize, y: usize, rgb: Rgb, a: f32| mix(&mut onto[(y * w + x) * 4..][..4], rgb, a);
        let kept = if self.still { 1.0 - checked } else { 1.0 };

        // The language on the left of the wave, the key on its right.
        for (i, t) in self.tags.iter().enumerate() {
            if t.w == 0 {
                continue;
            }
            let left = if i == 0 { middle - half - gap - t.w as f32 } else { middle + half + gap }.round();
            let top = (axis - t.h as f32 / 2.0).round();
            for y in 0..t.h {
                for x in 0..t.w {
                    let (xx, yy) = (left + x as f32, top + y as f32);
                    let a = t.alpha[y * t.w + x] as f32 / 255.0;
                    if a > 0.0 && xx >= 0.0 && yy >= 0.0 && (xx as usize) < w && (yy as usize) < h {
                        blend(xx as usize, yy as usize, pale, a * 0.75 * (1.0 - sparked) * kept);
                    }
                }
            }
        }

        // The lines. The older ones are dimmer, and fade out on their way up.
        let sweep = self.mood != Some(Mood::Live) && self.mood != Some(Mood::Problem);
        for (i, r) in &self.rows {
            let up = self.bottom - *i as f32;
            let strength = strength(up, self.most(), older).max(0.0) * smooth(r.opacity) * kept;
            if strength <= 0.0 {
                continue;
            }
            // The newest line sits a little lower, so that it is close to the wave.
            let top = floor - (under + (up + 1.0) * LINE - closer * (1.0 - up.clamp(0.0, 1.0))) * s + (LINE * s - r.mask.h as f32) / 2.0;
            // Between two rows of pixels while moving, so that it glides instead of stepping.
            let (row, part) = (top.floor(), top - top.floor());
            let left = match column {
                0 => e_left,
                2 => e_left + wide - r.width,
                _ => w as f32 / 2.0 - r.width / 2.0,
            }
            .round();
            let right = left + r.width;
            for x in 0..r.mask.w {
                let at = left + x as f32;
                if at < 0.0 || at >= w as f32 {
                    continue;
                }
                let seen = if r.width < r.mask.w as f32 { ((right - at) / (18.0 * s)).clamp(0.0, 1.0) } else { 1.0 };
                let unsure = ((x as f32 - r.settled) / (4.0 * s)).clamp(0.0, 1.0);
                let sure = 1.0 - (1.0 - dim) * unsure;
                let tint = if r.big { unsure } else { 1.0 };
                let followed = r.colored.iter().any(|&(from, to)| (from..to).contains(&(x as f32 + 0.5)));
                let plain = || std::array::from_fn(|c| text[c] + (pale[c] - text[c]) * tint);
                let ink: Rgb = alarm.unwrap_or_else(|| if followed { accent } else { plain() });
                // A light that passes over the text while there's nothing to read yet.
                let light = if sweep { 0.62 + 0.38 * (1.0 - ((at / (150.0 * s) - self.time * 0.9).rem_euclid(2.0) - 1.0).abs() * 2.2).max(0.0) } else { 1.0 };
                let cover = |y: usize| r.mask.alpha.get(y * r.mask.w + x).copied().unwrap_or(0) as f32 / 255.0;
                for y in 0..=r.mask.h {
                    let above = if y > 0 { cover(y - 1) } else { 0.0 };
                    let a = cover(y) * (1.0 - part) + above * part;
                    let yy = row + y as f32;
                    if a > 0.0 && yy >= 0.0 && yy < h as f32 {
                        blend(at as usize, yy as usize, ink, a * seen * sure * light * strength);
                    }
                }
            }
        }

        if let Some(apart) = apart {
            let area = [e_left, above, e_left + wide, above + tall];
            draw_in(&mut px, &apart, w, area, [middle, axis], 1.0 - pulled, 1.0 - smooth((pulled - 0.6) / 0.4));
        }

        let o = self.opacity;
        if o < 1.0 {
            px.iter_mut().for_each(|p| *p = (*p as f32 * o) as u8);
        }
        // It comes from the edge of the screen it is at.
        let mut edges = [e_left, above, e_right, below].map(|v| v as usize);
        if place.glass && !self.still {
            let left = 1.0 - (self.age / RISING).min(1.0);
            edges[if top_edge { 1 } else { 3 }] += (RISE * s * left.powi(3)).round() as usize;
        }
        Frame { w, h, pixels: px, edges, radius: RADIUS * s, place: self.look.place }
    }
}

/// A line of one thickness through its points, drawn by how far each pixel is from the nearest part of it.
fn stroke(px: &mut [u8], [w, h]: [usize; 2], [left, top]: [f32; 2], thick: f32, line: &Stroke) {
    let reach = thick + 1.0;
    let at = line.points.map(|[x, y]| [left + x, top + y]);
    let (mut from, mut to) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in at {
        for c in 0..2 {
            (from[c], to[c]) = (from[c].min(p[c] - reach), to[c].max(p[c] + reach));
        }
    }
    let [x0, y0] = from.map(|v| v.max(0.0) as usize);
    let (x1, y1) = ((to[0].max(0.0) as usize + 1).min(w), (to[1].max(0.0) as usize + 1).min(h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    // The strongest of the parts counts, so that the joints aren't darker.
    let wide = x1 - x0;
    let mut cover = vec![0f32; wide * (y1 - y0)];
    for (i, s) in at.windows(2).enumerate() {
        let (a, b) = (s[0], s[1]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = (dx * dx + dy * dy).max(1e-6);
        for y in (a[1].min(b[1]) - reach).max(y0 as f32) as usize..((a[1].max(b[1]) + reach).max(0.0) as usize + 1).min(y1) {
            for x in (a[0].min(b[0]) - reach).max(x0 as f32) as usize..((a[0].max(b[0]) + reach).max(0.0) as usize + 1).min(x1) {
                let (px, py) = (x as f32 + 0.5 - a[0], y as f32 + 0.5 - a[1]);
                let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
                let strength = line.strength[i] + (line.strength[i + 1] - line.strength[i]) * t;
                let alpha = (0.5 + thick - (px - t * dx).hypot(py - t * dy)).clamp(0.0, 1.0) * strength;
                let c = &mut cover[(y - y0) * wide + x - x0];
                *c = c.max(alpha);
            }
        }
    }
    for (i, a) in cover.into_iter().enumerate().filter(|(_, a)| *a > 0.0) {
        mix(&mut px[((y0 + i / wide) * w + x0 + i % wide) * 4..][..4], line.color, a);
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
mod tests {
    use super::*;

    fn wrapped(text: &str, width: usize) -> Vec<String> {
        let mut l = Lines::default();
        l.set(text, |t| t.chars().count() <= width);
        (0..l.ends.len()).map(|i| l.line(i).to_string()).collect()
    }

    #[test]
    fn wraps_lines() {
        assert_eq!(wrapped("one two three", 20), ["one two three"]);
        assert_eq!(wrapped("one two three", 7), ["one two", "three"]);
        assert_eq!(wrapped("one incomprehensible two", 8), ["one", "incompre", "hensible", "two"]);
        assert_eq!(wrapped("途中で車いすに乗った。はい", 10), ["途中で車いすに乗っ", "た。はい"]);
        assert_eq!(wrapped("", 8), [""; 0]);
        assert_eq!(wrapped("abc", 0), ["a", "b", "c"]);
    }

    #[test]
    fn finished_lines_stay() {
        let words: Vec<String> = (0..3000).map(|i| format!("слово{}", i % 37)).collect();
        let (mut l, mut measured) = (Lines::default(), 0);
        for n in 1..=words.len() {
            let text = words[..n].join(" ");
            let before = l.ends.clone();
            l.set(&text, |t| { measured += 1; t.chars().count() <= 40 });
            let same = before.len().saturating_sub(1);
            assert_eq!(l.ends[..same], before[..same]);
        }
        let mut whole = Lines::default();
        whole.set(&l.text, |t| t.chars().count() <= 40);
        assert_eq!(l.ends, whole.ends);
        assert!(measured < 3000 * 25, "{measured}");
        // Changed words are wrapped anew.
        l.set("зовсім інше", |t| t.chars().count() <= 40);
        assert_eq!(l.ends.len(), 1);
    }

    struct Fake(Place);
    impl Screen for Fake {
        const FPS: u32 = 60;
        fn place(&mut self) -> Place { self.0 }
        fn width(&mut self, text: &str, scale: f32) -> f32 { text.chars().count() as f32 * 9.0 * scale }
        fn line(&mut self, text: &str, scale: f32) -> Mask {
            let (w, h) = (self.width(text, scale) as usize, (25.0 * scale) as usize);
            Mask { w, h, alpha: vec![200; w * h] }
        }
        fn show(&mut self, _: &Frame) {}
        fn hide(&mut self) {}
    }

    #[test]
    fn colors_what_is_marked() {
        // The newest line is "one two three", and the one before it takes the start of the request.
        let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: false });
        let text = format!("{}one two three", "word ".repeat(14));
        let at = text.find("two").unwrap();
        let mut l = Label::default();
        // Blue has much more green than red, unlike white and pale.
        let blue = |l: &mut Label| {
            for _ in 0..60 {
                l.step(0.016, 0.0);
            }
            let f = l.draw();
            let row = &l.rows[l.rows.keys().next_back().unwrap()];
            let left = ((f.w as f32 - row.width) / 2.0).round() as usize;
            // The row of pixels through the middle of the newest line.
            let y = (HARD[1] + l.height * LINE - LINE / 2.0 + 4.0) as usize;
            (0..row.mask.w).map(|x| { let p = &f.pixels[(y * f.w + left + x) * 4..]; p[1] as f32 > 1.7 * p[2] as f32 }).collect::<Vec<_>>()
        };
        // Set twice: the color changes while the text stays.
        l.set(&mut screen, &Look::FIRST, Mood::Live, &text, &[]);
        assert!(blue(&mut l).iter().all(|b| !b));
        l.set(&mut screen, &Look::FIRST, Mood::Live, &text, std::slice::from_ref(&(at..at + 3)));
        let drawn = blue(&mut l);
        let line = l.lines.line(l.lines.ends.len() - 1).to_string();
        let start = line.find("two").unwrap();
        // The fake screen's letters are all 9 wide.
        for (x, b) in drawn.iter().enumerate() {
            let inside = (9 * (start - 1)..9 * (start + 3)).contains(&x);
            assert_eq!(*b, inside, "{x}");
        }
        // A mark that begins in the older line goes on in the newest one.
        l.set(&mut screen, &Look::FIRST, Mood::Live, &text, std::slice::from_ref(&(5..text.len())));
        assert!(l.rows.values().all(|r| !r.colored.is_empty()));
        assert!(blue(&mut l)[..9 * start].iter().all(|b| *b));
        // Right to left, nothing is colored.
        assert!(spans(&mut screen, "שלום עולם", std::slice::from_ref(&(0..8)), 1.0).is_empty());
    }

    #[test]
    fn draws_every_state() {
        for (glass, scale, width) in [(true, 1.0, 1000.0), (true, 2.0, 700.0), (false, 1.25, 1000.0)] {
            for theme in 0..look::THEMES.len() {
                let look = Look { theme, lines: 1 + theme % 3, solid: theme % 2 == 1, place: theme, ..Look::FIRST };
                let mut screen = Fake(Place { scale, width, glass });
                let mut l = Label::default();
                let long = "слово ".repeat(60);
                for (mood, text) in [(Mood::Listening, "Listening"), (Mood::Live, "one"), (Mood::Live, &long), (Mood::Live, "less"), (Mood::Working, "…"), (Mood::Problem, "No"), (Mood::Live, "")] {
                    l.set(&mut screen, &look, mood, text, &[]);
                    for _ in 0..30 {
                        l.step(0.03, 1.0);
                        let f = l.draw();
                        assert_eq!(f.pixels.len(), f.w * f.h * 4);
                        assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
                    }
                    assert_eq!(l.height, l.wanted_height());
                    assert!(l.rows.len() <= look.lines + 1);
                }
                l.leaving = true;
                l.step(1.0, 0.0);
                assert!(l.idle());
            }
        }
    }

    #[test]
    fn the_check_mark_goes_by_itself() {
        let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: true });
        let lived = |l: &mut Label, seconds: f32| {
            for _ in 0..(seconds * 60.0) as usize {
                l.step(1.0 / 60.0, 0.5);
            }
        };
        let shown = |screen: &mut Fake, look: Look| {
            let mut l = Label::default();
            l.set(screen, &look, Mood::Live, "one", &[]);
            lived(&mut l, 1.0);
            l.finish();
            l
        };
        let mut l = shown(&mut screen, Look::FIRST);
        lived(&mut l, PULL + HELD - 0.05);
        assert!(!l.idle() && l.opacity == 1.0 && l.checked() == 1.0);
        lived(&mut l, FADE + 0.1);
        assert!(l.idle());
        l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
        assert!(l.done.is_none() && !l.idle());
        // Without a wave there's nothing to turn into one.
        let mut l = shown(&mut screen, Look { wave: false, ..Look::FIRST });
        assert!(l.leaving && l.done.is_none());
        lived(&mut l, FADE + 0.05);
        assert!(l.idle());
        // A new dictation takes its place, with no wait.
        let mut l = shown(&mut screen, Look::FIRST);
        lived(&mut l, 0.2);
        l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
        assert!(l.done.is_none() && l.opacity == 1.0 && !l.leaving);
    }

    /// The words and the background close in on the check mark, and only it is left, with a little behind it.
    #[test]
    fn the_check_mark_draws_everything_in() {
        for (solid, place) in (0..look::PLACES.len()).flat_map(|p| [(false, p), (true, p)]) {
            let look = Look { solid, place, ..Look::FIRST };
            let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Live, "See you at the office", &[]);
            beside(&mut l, &mut screen, "EN", "Right Ctrl");
            for _ in 0..60 {
                l.step(1.0 / 60.0, 0.5);
            }
            let covered = |f: &Frame| f.pixels.chunks_exact(4).filter(|p| p[3] > 8).count();
            // The words are the only thing that is nearly white. How far they are spread.
            let spread = |f: &Frame| {
                let at: Vec<usize> = f.pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[2] > 150).map(|(i, _)| i % f.w).collect();
                at.iter().max().map_or(0, |m| m - at.iter().min().unwrap())
            };
            let before = l.draw();
            let (mut area, mut wide) = (covered(&before), spread(&before));
            let all = area;
            assert!(wide > 100);
            l.finish();
            for _ in 0..(PULL * 60.0) as usize + 1 {
                l.step(1.0 / 60.0, 0.5);
                let f = l.draw();
                assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
                assert!(covered(&f) <= area + 60 && spread(&f) <= wide + 1, "{solid} {place}: {} after {area}, {} after {wide}", covered(&f), spread(&f));
                (area, wide) = (covered(&f), spread(&f));
            }
            assert!(wide == 0 && area > 300 && area * 8 < all, "{solid} {place}: {wide}, {area} of {all}");
        }
    }

    /// With the wave off, the words are all that tells of it.
    #[test]
    fn a_problem_is_told_in_red() {
        for (theme, t) in look::THEMES.iter().enumerate() {
            for wave in [true, false] {
                let look = Look { theme, wave, ..Look::FIRST };
                assert!(look::contrast(look.problem_words(), t.back) >= 4.5, "{}", t.name);
                let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: false });
                let mut l = Label::default();
                l.set(&mut screen, &look, Mood::Problem, "No speech heard", &[]);
                l.step(1.0, 0.0);
                // All that differs from the background: the words, and the line if there is one.
                let f = l.draw();
                let drawn: Vec<_> = f.pixels.chunks_exact(4).zip(l.back.1.chunks_exact(4)).filter(|(a, b)| a != b).map(|(a, _)| a).collect();
                assert!(drawn.len() > 500, "{}", t.name);
                // Blue, green, red. The faintest edges are mostly the background.
                let strongest = drawn.iter().filter(|p| p[2] as u32 > p[1] as u32 + 40 && p[2] as u32 > p[0] as u32 + 30).count();
                assert!(strongest * 2 > drawn.len(), "{} {wave}: {strongest} of {}", t.name, drawn.len());
            }
        }
    }

    /// The spark and the check mark stay in the part for the contents, even where there is nothing below it.
    #[test]
    fn signs_stay_in_their_place() {
        for (glass, scale) in [(true, 1.0), (false, 1.25), (false, 2.0)] {
            for place in 0..look::PLACES.len() {
                let look = Look { place, solid: false, ..Look::FIRST };
                let mut screen = Fake(Place { scale, width: 1000.0, glass });
                let mut l = Label::default();
                l.set(&mut screen, &look, Mood::Ai, "", &[]);
                // Without motion, so that the background is where it stays.
                l.still = true;
                l.step(0.1, 0.0);
                for turn in 0..2 {
                    // The spark as it breathes and turns, then the check mark.
                    for n in 0..100 {
                        // There the background goes too: see `the_check_mark_draws_everything_in`.
                        l.still = turn == 1 && glass;
                        (l.age, l.turned, l.opacity, l.time) = (1.0, 1.0, 1.0, n as f32 * 0.03);
                        l.done = (turn == 1).then_some(n as f32 * 0.01);
                        // With no words and no tags, all that differs from the background is the sign.
                        let with = l.draw();
                        let [_, above, _, below] = with.edges;
                        for (i, (a, b)) in with.pixels.chunks_exact(4).zip(l.back.1.chunks_exact(4)).enumerate() {
                            let y = i / with.w;
                            assert!(a == b || (y + 1 >= above && y <= with.h - below), "{place} {turn} {n}: {y} of {}", with.h);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn still_is_all_there_at_once() {
        let mut screen = Fake(Place { scale: 1.0, width: 1000.0, glass: true });
        let mut l = Label { still: true, ..Label::default() };
        l.set(&mut screen, &Look::FIRST, Mood::Ai, "Rewriting", &[]);
        l.step(1.0 / 60.0, 0.0);
        let first = l.draw();
        assert_eq!((l.opacity, l.sparked()), (1.0, 1.0));
        // The spark doesn't move.
        l.step(0.3, 0.0);
        let spark = |f: &Frame| f.pixels.chunks_exact(4).enumerate().filter(|(_, p)| p[2] > 200 && p[1] < 180).map(|(i, _)| i).collect::<Vec<_>>();
        let later = l.draw();
        assert!(!spark(&first).is_empty() && spark(&first) == spark(&later) && first.edges == later.edges);
        l.finish();
        assert_eq!(l.checked(), 1.0);
        l.step(HELD, 0.0);
        l.step(0.01, 0.0);
        assert!(l.idle());
    }

    /// Puts a language and a key beside the wave, without the ones that all tests share.
    fn beside(l: &mut Label, screen: &mut Fake, language: &str, key: &str) {
        let s = l.unit(screen.0);
        l.tag(screen, s, [language, key]);
    }

    /// Every way the label can be set up, on a usual screen and on narrow ones: the background stays on the screen, and
    /// nothing is drawn outside the place for the contents, so nothing is cut off either.
    #[test]
    fn nothing_leaves_its_place() {
        let text = "слово ".repeat(60);
        for (glass, scale, width) in [(true, 1.0, 1920.0), (false, 1.25, 1000.0), (true, 2.0, 1400.0), (true, 1.5, 800.0)] {
            for n in 0..look::PLACES.len() * look::SIZES.len() * 3 * 8 {
                let (place, size, lines, on) = (n % 6, n / 6 % 4, 1 + n / 24 % 3, n / 72);
                let look = Look { place, size, lines, solid: on & 1 != 0, wave: on & 2 == 0, tags: on & 4 == 0, ..Look::FIRST };
                let what = format!("{look:?} on {width}");
                let mut screen = Fake(Place { scale, width, glass });
                let mut l = Label::default();
                l.set(&mut screen, &look, Mood::Live, &text, &[]);
                beside(&mut l, &mut screen, "Ukrainian", "Right Ctrl to stop");
                for _ in 0..40 {
                    l.step(0.05, 1.0);
                }
                let full = l.draw();
                let area = [-100, 50, width as i32, 1200];
                let (x, y) = position(area, &full, scale);
                assert!(x >= area[0] && x + full.w as i32 <= area[0] + area[2], "{what}: {x} {}", full.w);
                assert!(y >= area[1] && y + full.h as i32 <= area[1] + area[3], "{what}: {y} {}", full.h);
                assert!(l.rows.values().all(|r| r.width <= l.width + 1.0), "{what}");
                // The same without the words, the wave and the tags: what differs is where they are.
                let under = if l.bar() { WAVE / LINE } else { 0.0 };
                l.rows.clear();
                l.tags = Default::default();
                (l.look.wave, l.look.tags) = (false, false);
                // Still as tall as it was.
                l.height += under;
                let empty = l.draw();
                assert_eq!((empty.w, empty.h), (full.w, full.h), "{what}");
                let [left, above, right, below] = full.edges;
                let mut drawn = 0;
                for (i, (a, b)) in full.pixels.chunks_exact(4).zip(empty.pixels.chunks_exact(4)).enumerate() {
                    if a != b {
                        let (x, y) = (i % full.w, i / full.w);
                        drawn += 1;
                        assert!(x + 1 >= left && x <= full.w - right, "{what}: {x} of {}", full.w);
                        assert!(y + 1 >= above && y <= full.h - below, "{what}: {y} of {}", full.h);
                    }
                }
                assert!(drawn > 1000, "{what}");
            }
        }
    }

    #[test]
    fn the_newest_line_and_what_is_below_it() {
        let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
        let mut tall = |look: Look, language: &str| {
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Listening, "Listening", &[]);
            beside(&mut l, &mut screen, language, "");
            l.step(1.0, 0.0);
            let f = l.draw();
            f.h - f.edges[1] - f.edges[3]
        };
        // Only with nothing below the words is there no room for it.
        assert_eq!(tall(Look::FIRST, ""), (LINE + WAVE) as usize);
        assert_eq!(tall(Look { wave: false, ..Look::FIRST }, "Ukrainian"), (LINE + WAVE) as usize);
        assert_eq!(tall(Look { wave: false, ..Look::FIRST }, ""), LINE as usize);
        assert_eq!(tall(Look { wave: false, tags: false, ..Look::FIRST }, "Ukrainian"), LINE as usize);
    }

    #[test]
    fn new_words_keep_the_lines_on_screen() {
        for size in 0..look::SIZES.len() {
            let mut screen = Fake(Place { scale: 1.25, width: 1920.0, glass: true });
            let mut l = Label::default();
            let look = Look { size, ..Look::FIRST };
            l.set(&mut screen, &look, Mood::Live, "one two", &[]);
            l.step(1.0, 0.0);
            l.set(&mut screen, &look, Mood::Live, "one two three", &[]);
            assert_eq!(l.rows.values().map(|r| r.opacity).collect::<Vec<_>>(), [1.0], "size {size}");
        }
    }

    #[test]
    fn a_preview_is_what_the_label_draws() {
        let mut screen = Fake(Place { scale: 1.25, width: 900.0, glass: true });
        let (text, marks) = ("We can confirm the date, new line, and I'll send the notes to everyone on the team today", [25..34]);
        for look in [Look::FIRST, Look { theme: 3, size: 3, lines: 3, place: 2, solid: false, ..Look::FIRST }, Look { wave: false, ..Look::FIRST }] {
            let shown = preview(&mut screen, &look, text, &marks, ["EN", "Right Ctrl"], 3.0);
            // As on screen: it appears, and lives for three seconds.
            let mut l = Label::default();
            l.set(&mut screen, &look, Mood::Live, text, &marks);
            beside(&mut l, &mut screen, "EN", "Right Ctrl");
            for _ in 0..192 {
                l.step(PREVIEW_STEP, voice(l.time));
            }
            let f = l.draw();
            assert_eq!((shown.w, shown.h, shown.edges, shown.radius), (f.w, f.h, f.edges, f.radius), "{look:?}");
            assert!(shown.pixels == f.pixels, "{look:?}");
            let later = preview(&mut screen, &look, text, &marks, ["EN", "Right Ctrl"], 3.3);
            assert_eq!(later.pixels != shown.pixels, look.wave, "{look:?}");
        }
    }

    /// The ends of long lines, on the theme for those who need it most.
    #[test]
    fn high_contrast_is_dense_under_long_lines() {
        let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
        let text = "слово ".repeat(60);
        // How dense the background is where the newest line can begin, at its middle.
        let mut at_the_end = |theme: usize, lines: usize| {
            let f = preview(&mut screen, &Look { theme, lines, solid: false, ..Look::FIRST }, &text, &[], ["", ""], 3.0);
            let y = f.h - f.edges[3] - (WAVE + LINE / 2.0) as usize;
            f.pixels[(y * f.w + f.edges[0] - 1) * 4 + 3]
        };
        let contrast = look::THEMES.iter().position(|t| t.id == "contrast").unwrap();
        for lines in [1, 2] {
            assert!(at_the_end(contrast, lines) > 230, "{lines}");
            assert!(at_the_end(0, lines) < 100, "{lines}");
        }
    }

    #[test]
    fn keeps_its_look_while_on_screen() {
        let mut screen = Fake(Place { scale: 1.0, width: 1920.0, glass: true });
        let mut l = Label::default();
        let other = Look { theme: 3, ..Look::FIRST };
        l.set(&mut screen, &Look::FIRST, Mood::Listening, "Listening", &[]);
        l.step(0.1, 0.0);
        l.set(&mut screen, &other, Mood::Live, "one", &[]);
        assert_eq!(l.look, Look::FIRST);
        l.leaving = true;
        l.step(1.0, 0.0);
        l.set(&mut screen, &other, Mood::Live, "one", &[]);
        assert_eq!(l.look, other);
    }

    /// Dimmed words can still be read on every theme, the light one too.
    #[test]
    fn dim_words_can_be_read() {
        for t in look::THEMES {
            let light = look::contrast(t.back, [0; 3]) > look::contrast(t.back, [255; 3]);
            let (older, dim) = if light { ([LIGHT, LIGHT - 0.08], LIGHT) } else { (OLDER, UNSURE) };
            for a in [older[0], older[1], dim] {
                let seen = std::array::from_fn(|c| (t.back[c] as f32 + (t.pale[c] as f32 - t.back[c] as f32) * a) as u8);
                assert!(look::contrast(seen, t.back) >= 3.0, "{} at {a}", t.name);
            }
        }
    }
}
