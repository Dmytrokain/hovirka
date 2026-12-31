//! The words near the bottom of the screen: no frame, just a soft navy gradient behind them, and a short cyan line
//! below that moves with the voice, with the language and the key held beside it. The newest line is the larger one,
//! and its last word stays dim while it may still change; the line before it moves up, dims and disappears.
//!
//! It's drawn here, the same for every system, on a thread of its own so that neither the keys nor the recognition
//! wait for it. The system only turns lines into pictures and puts the result on screen (`Screen`).

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::{Mutex, OnceLock};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::audio;


#[derive(Clone, Copy, PartialEq)]
pub enum Mood {
    /// Waiting for the first words.
    Listening,
    /// Showing the words so far.
    Live,
    /// The key is up, the text isn't ready yet.
    Working,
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
}

/// Where the picture's top left corner goes, for one of `look::PLACES`. `area` is the usable part of the screen: left,
/// top, width and height.
pub fn position(_place: usize, area: [i32; 4], f: &Frame, scale: f32) -> (i32, i32) {
    let [x, y, w, h] = area;
    (x + (w - f.w as i32) / 2, y + h - (GAP * scale).round() as i32 - (f.h - f.edges[3]) as i32)
}

pub trait Screen {
    const FPS: u32;
    /// Finds the screen the user is working on. Called whenever the text changes.
    fn place(&mut self) -> Place;
    /// How wide a line of text is.
    fn width(&mut self, text: &str, scale: f32) -> f32;
    fn line(&mut self, text: &str, scale: f32) -> Mask;
    fn show(&mut self, frame: &Frame);
    fn hide(&mut self);
}

/// What to show: the mood, the text, and the parts of it to color. None hides.
type Message = Option<(Mood, String, Vec<Range<usize>>)>;

static LABEL: OnceLock<Sender<Message>> = OnceLock::new();
/// What is shown at the two ends of the wave: the language, and the key that is held.
static TAGS: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));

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
    _ = LABEL.get().map(|l| l.send(Some((mood, text.into(), Vec::new()))));
}

/// The words so far, with the parts that will be followed, not typed, in blue. `marks` are bytes of `text`, in order:
/// see `text::commands_in`.
pub fn show_live(text: &str, marks: Vec<Range<usize>>) {
    _ = LABEL.get().map(|l| l.send(Some((Mood::Live, text.into(), marks))));
}

pub fn hide() {
    _ = LABEL.get().map(|l| l.send(None));
}

fn run<S: Screen>(mut screen: S, rx: Receiver<Message>) {
    let mut label = Label::default();
    let mut last = Instant::now();
    loop {
        // Nothing runs while the label is hidden.
        let mut msg = if label.idle() {
            let Ok(m) = rx.recv() else { return };
            last = Instant::now();
            Some(m)
        } else {
            None
        };
        // Only the latest matters.
        while let Ok(m) = rx.try_recv() {
            msg = Some(m);
        }
        match msg {
            Some(Some((mood, text, marks))) => label.set(&mut screen, mood, &text, &marks),
            Some(None) => label.leaving = true,
            None => {}
        }
        let now = Instant::now();
        label.step((now - last).as_secs_f32().min(0.1), audio::level());
        last = now;
        if label.idle() {
            screen.hide();
            continue;
        }
        screen.show(&label.draw());
        std::thread::sleep(Duration::from_secs(1).div_f32(S::FPS as f32).saturating_sub(now.elapsed()));
    }
}

/// Where a line may end: after a space, and between the characters of languages written without spaces.
fn may_break(before: char, after: char) -> bool {
    let alone = |c| matches!(c, '\u{2E80}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}');
    before == ' ' || ((alone(before) || alone(after)) && !"。、，．！？：；）」』ー々っゃゅょッャュョ.,!?:;)".contains(after))
}

/// A text cut into lines. Finished lines stay as they are when words are added.
#[derive(Default)]
struct Lines {
    text: String,
    /// Where each line ends.
    ends: Vec<usize>,
}

impl Lines {
    fn set(&mut self, text: &str, mut fits: impl FnMut(&str) -> bool) {
        let same = self.text.char_indices().zip(text.chars()).find(|((_, a), b)| a != b).map_or(self.text.len().min(text.len()), |((i, _), _)| i);
        // Where a line ends depends on the word after it.
        let keep = self.ends.iter().skip(1).take_while(|e| **e < same).count();
        self.ends.truncate(keep);
        self.text = text.into();
        let mut from = self.ends.last().copied().unwrap_or(0);
        while from < text.len() {
            from += line_length(&text[from..], &mut fits);
            self.ends.push(from);
        }
    }

    /// Where a line's words are in the text, without the spaces around them.
    fn range(&self, i: usize) -> Range<usize> {
        let from = if i == 0 { 0 } else { self.ends[i - 1] };
        let line = &self.text[from..self.ends[i]];
        let start = from + line.len() - line.trim_start().len();
        start..start + line.trim().len()
    }

    fn line(&self, i: usize) -> &str {
        &self.text[self.range(i)]
    }
}

/// The parts of `marks` that fall into this line of the text, counted from the line's start.
pub fn within(marks: &[Range<usize>], line: Range<usize>) -> Vec<Range<usize>> {
    let cut = marks.iter().map(|m| m.start.max(line.start)..m.end.min(line.end));
    cut.filter(|m| !m.is_empty()).map(|m| m.start - line.start..m.end - line.start).collect()
}

/// Scripts written from right to left. In their lines, the width of what comes before a place doesn't tell where on
/// screen it is.
fn right_to_left(c: char) -> bool {
    matches!(c, '\u{0590}'..='\u{08FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFF}' | '\u{10800}'..='\u{10FFF}' | '\u{1E800}'..='\u{1EFFF}')
}

/// Where the marked parts of a line are on screen, from the line's left edge.
fn spans(screen: &mut impl Screen, text: &str, marks: &[Range<usize>], scale: f32) -> Vec<(f32, f32)> {
    // Better all white than the wrong part blue.
    if marks.is_empty() || text.chars().any(right_to_left) {
        return Vec::new();
    }
    // To the line's end, no matter how the picture was rounded.
    let mut to = |end: usize| match end {
        0 => 0.0,
        n if n == text.len() => f32::MAX,
        n => screen.width(&text[..n], scale),
    };
    // A space before a mark isn't measured: some systems leave it out at the end, and some don't.
    marks.iter().map(|m| (to(text[..m.start].trim_end().len()), to(m.end))).collect()
}

/// How much of the text goes on its first line.
fn line_length(text: &str, fits: &mut impl FnMut(&str) -> bool) -> usize {
    // No line holds more than this.
    let part = &text[..text.char_indices().nth(200).map_or(text.len(), |c| c.0)];
    if part.len() == text.len() && fits(text.trim_end()) {
        return text.len();
    }
    let mut longest = |places: &[usize]| places.partition_point(|&p| fits(part[..p].trim_end())).checked_sub(1).map(|i| places[i]);
    let places = || part.char_indices().zip(part.chars().skip(1)).map(|((i, a), b)| (i + a.len_utf8(), a, b));
    let good: Vec<usize> = places().filter(|p| may_break(p.1, p.2)).map(|p| p.0).collect();
    // A word that's too long for a line is cut anywhere.
    longest(&good).or_else(|| longest(&places().map(|p| p.0).collect::<Vec<_>>())).unwrap_or(part.chars().next().map_or(1, char::len_utf8))
}

/// Seconds to appear and to disappear.
const FADE: f32 = 0.16;
const MAX_LINES: usize = 2;
// In units of 1/96 inch.
const TEXT_WIDTH: f32 = 640.0;
const LINE: f32 = 28.0;
/// How much smaller the line before the newest is.
const SMALL: f32 = 0.82;
/// How bright the line before the newest is.
const OLDER: f32 = 0.55;
/// How bright the last word is while it may still change.
const UNSURE: f32 = 0.6;
/// The part below the text that the wave has for itself.
const WAVE: f32 = 34.0;
/// Half the wave's length, at most.
const WAVE_HALF: f32 = 120.0;
/// The size of the language and the key beside the wave, against the text.
const TAG: f32 = 0.68;
/// From the wave to the bottom edge of the screen, or of the part that the taskbar leaves free.
const GAP: f32 = 36.0;
/// How far the gradient reaches beyond the contents: at the sides, above, and below.
const SOFT: [f32; 3] = [170.0, 110.0, GAP];
/// How dense the cloud is in its middle, and how far out (from 0 to 1) it stays that dense.
const CLOUD: f32 = 0.94;
const CORE: f32 = 0.38;
/// The same for a solid background.
const HARD: [f32; 3] = [22.0, 12.0, 0.0];
/// Seconds a sound takes from the middle of the wave to its ends.
const TRAVEL: f32 = 0.55;
/// Loudness is remembered this many times a second.
const RATE: f32 = 60.0;

type Rgb = [f32; 3];
/// A deep navy, softer than black.
const BACK: Rgb = [10.0, 22.0, 48.0];
const TEXT: Rgb = [250.0, 250.0, 252.0];
/// For what is less important: the older line, the unsure word, the language and the key.
const PALE: Rgb = [200.0, 220.0, 255.0];
const BLUE: Rgb = [90.0, 200.0, 250.0];
const ORANGE: Rgb = [255.0, 159.0, 10.0];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A dark cloud that rises from the edge of the screen: half an ellipse standing on the bottom edge, solid in the
/// middle and dissolving towards its rim, so that it looks round rather than like a blurred box.
fn gradient(w: usize, h: usize) -> Vec<u8> {
    let (rx, ry) = (w as f32 / 2.0, h as f32);
    let mut pixels = Vec::with_capacity(w * h * 4);
    let mut noise = 0x9E37_79B9u32;
    for y in 0..h {
        let dy = (h as f32 - y as f32 - 0.5) / ry;
        for x in 0..w {
            let dx = (x as f32 + 0.5 - rx) / rx;
            let r = (dx * dx + dy * dy).sqrt();
            let a = CLOUD * smooth(1.0 - (r - CORE) / (1.0 - CORE)).powf(1.4);
            // A little noise, or the gradient would show steps.
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let alpha = (a * 255.0 + (noise >> 24) as f32 / 256.0) as u8;
            pixels.extend([BACK[2], BACK[1], BACK[0]].map(|v| ((v * a + 0.5) as u8).min(alpha)));
            pixels.push(alpha);
        }
    }
    pixels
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
    blue: Vec<(f32, f32)>,
    /// Glides to the text's width, so that new words push the others aside smoothly.
    width: f32,
    opacity: f32,
}

#[derive(Default)]
struct Label {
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
    /// The finished background, and the sizes it was made for.
    back: ([f32; 4], Vec<u8>),
    /// The language and the key, beside the wave.
    tags: [Mask; 2],
}

impl Label {
    fn idle(&self) -> bool {
        self.mood.is_none() || (self.leaving && self.opacity <= 0.0)
    }

    fn set(&mut self, screen: &mut impl Screen, mood: Mood, text: &str, marks: &[Range<usize>]) {
        let place = screen.place();
        let s = place.scale;
        let fresh = self.idle();
        let moved = self.place.is_none_or(|p| p.scale != s || p.width != place.width || p.glass != place.glass);
        if fresh || moved || self.mood != Some(mood) {
            self.lines = Lines::default();
            self.rows.clear();
        }
        let jump = self.rows.is_empty();
        let soft = if place.glass { SOFT } else { HARD };
        let width = (TEXT_WIDTH * s).min(place.width - 2.0 * soft[0] * s).max(80.0).round();
        self.width = width;
        self.lines.set(text, |t| screen.width(t, s) <= width);
        if fresh || moved || self.mood != Some(mood) {
            let (language, key) = TAGS.lock().unwrap_or_else(|e| e.into_inner()).clone();
            let mut tag = |t: &str| if t.is_empty() { Mask::default() } else { screen.line(t, s * TAG) };
            self.tags = [tag(&language), tag(&key)];
        }

        // One more than can be seen, for while they move.
        let count = self.lines.ends.len();
        let first = count.saturating_sub(MAX_LINES + 1);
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
                    (r.blue, r.marks) = (spans(screen, text, &marks, size), marks);
                }
                continue;
            }
            let (mask, blue) = (screen.line(text, size), spans(screen, text, &marks, size));
            match self.rows.get_mut(&i) {
                Some(r) => {
                    // A line that changes size takes its new width at once, or it would seem to shrink into place.
                    if r.big != big {
                        r.width = mask.w as f32;
                    }
                    (r.text, r.mask, r.big, r.settled, r.marks, r.blue) = (text.into(), mask, big, settled, marks, blue);
                }
                None => {
                    self.rows.insert(i, Row { text: text.into(), width: mask.w as f32, mask, big, settled, marks, blue, opacity: 0.0 });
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
            (self.opacity, self.level) = (0.0, 0.0);
            self.heard.clear();
        }
    }

    fn wanted_height(&self) -> f32 {
        self.lines.ends.len().clamp(1, MAX_LINES) as f32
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
        for r in self.rows.values_mut() {
            glide(&mut r.width, r.mask.w as f32, 0.07, 0.3);
            r.opacity = (r.opacity + dt / FADE).min(1.0);
        }
        let fade = if place.glass { dt / FADE } else { 1.0 };
        self.opacity = (self.opacity + if self.leaving { -fade } else { fade }).clamp(0.0, 1.0);
        self.time += dt;

        let level = match self.mood {
            Some(Mood::Working) => 0.45 * (0.5 + 0.5 * (self.time * 11.0).sin()).powi(2),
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
        let s = place.scale;
        let color = if self.mood == Some(Mood::Problem) { ORANGE } else { BLUE };
        let [side, above, below] = if place.glass { SOFT } else { HARD }.map(|v| (v * s).round());
        let (rows, wide) = (self.height, self.width);
        let tall = ((rows * LINE + WAVE) * s).round();
        let (w, h) = ((wide.round() + 2.0 * side) as usize, (tall + above + below) as usize);
        let middle = w as f32 / 2.0;
        let floor = above + tall;

        let key = [w as f32, h as f32, wide, above];
        if self.back.0 != key || self.back.1.is_empty() {
            self.back = (key, if place.glass { gradient(w, h) } else { [BACK[2] as u8, BACK[1] as u8, BACK[0] as u8, 255].repeat(w * h) });
        }
        let mut px = self.back.1.clone();
        let mut blend = |x: usize, y: usize, rgb: Rgb, a: f32| {
            let p = &mut px[(y * w + x) * 4..][..4];
            for (p, v) in p.iter_mut().zip([rgb[2], rgb[1], rgb[0], 255.0]) {
                *p = (*p as f32 + (v - *p as f32) * a + 0.5) as u8;
            }
        };

        // The wave: sounds start in the middle and travel to the ends.
        let axis = floor - WAVE * s * 0.42;
        let half = (wide / 2.0).min(WAVE_HALF * s);
        let reach = 9.0 * s;
        let height = |x: f32| {
            let ago = (x.abs() / half).min(1.0);
            let heard = (self.heard(ago) * 2.0 + self.heard((ago - 0.06).max(0.0)) + self.heard((ago + 0.06).min(1.0))) / 4.0;
            // Two waves of different lengths, so that it doesn't look mechanical.
            let shape = 0.72 * (x / s * 0.068 - self.time * 6.3).sin() + 0.28 * (x / s * 0.031 + self.time * 3.7).sin();
            shape * (0.05 + 0.95 * heard) * reach * smooth((1.0 - ago) * 1.6)
        };
        for x in (middle - half).max(0.0) as usize..((middle + half) as usize).min(w) {
            let dx = x as f32 + 0.5 - middle;
            let (y0, slope) = (height(dx), height(dx + 0.5) - height(dx - 0.5));
            let steep = (1.0 + slope * slope).sqrt();
            let ends = smooth((1.0 - dx.abs() / half) * 2.5);
            let span = (0.9 * s + 1.0) * steep;
            for y in (axis + y0 - span).max(0.0) as usize..((axis + y0 + span) as usize + 1).min(h) {
                let d = (y as f32 + 0.5 - axis - y0).abs() / steep;
                blend(x, y, color, (0.5 + 0.9 * s - d).clamp(0.0, 1.0) * ends);
            }
        }

        // The language on the left of the wave, the key on its right.
        let gap = 12.0 * s;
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
                        blend(xx as usize, yy as usize, PALE, a * 0.75);
                    }
                }
            }
        }

        // The lines. The older one is dimmer, and fades out on its way up.
        let sweep = self.mood != Some(Mood::Live) && self.mood != Some(Mood::Problem);
        for (i, r) in &self.rows {
            let up = self.bottom - *i as f32;
            let age = if up < 0.0 { 1.0 + up } else if up < 1.0 { 1.0 - (1.0 - OLDER) * up } else { OLDER * (1.0 - (up - 1.0) * 1.25) };
            let strength = age.max(0.0) * smooth(r.opacity);
            if strength <= 0.0 {
                continue;
            }
            // The newest line sits a little lower, so that it is close to the wave.
            let top = floor - (WAVE + (up + 1.0) * LINE - 4.0 * (1.0 - up.clamp(0.0, 1.0))) * s + (LINE * s - r.mask.h as f32) / 2.0;
            // Between two rows of pixels while moving, so that it glides instead of stepping.
            let (row, part) = (top.floor(), top - top.floor());
            let left = (middle - r.width / 2.0).round();
            let right = left + r.width;
            for x in 0..r.mask.w {
                let at = left + x as f32;
                if at < 0.0 || at >= w as f32 {
                    continue;
                }
                let seen = if r.width < r.mask.w as f32 { ((right - at) / (18.0 * s)).clamp(0.0, 1.0) } else { 1.0 };
                let unsure = ((x as f32 - r.settled) / (4.0 * s)).clamp(0.0, 1.0);
                let sure = 1.0 - (1.0 - UNSURE) * unsure;
                let tint = if r.big { unsure } else { 1.0 };
                let followed = r.blue.iter().any(|&(from, to)| (from..to).contains(&(x as f32 + 0.5)));
                let ink: Rgb = if followed { BLUE } else { std::array::from_fn(|c| TEXT[c] + (PALE[c] - TEXT[c]) * tint) };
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

        let o = self.opacity;
        if o < 1.0 {
            px.iter_mut().for_each(|p| *p = (*p as f32 * o) as u8);
        }
        Frame { w, h, pixels: px, edges: [side, above, side, below].map(|v| v as usize), radius: 20.0 * s }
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
    show(Mood::Listening, "Listening · Ukrainian");
    wait(1500);
    let words: Vec<&str> = text.split(' ').collect();
    for n in 1..=words.len() {
        show(Mood::Live, &words[..n].join(" "));
        wait(130);
    }
    wait(700);
    // A request and a command turn blue.
    let asked = "Milk and bread, new line, eggs. Hovirka, make it friendlier";
    let marks: Vec<_> = ["new line", "Hovirka"].iter().filter_map(|p| asked.find(p)).collect();
    show_live(asked, vec![marks[0]..marks[0] + "new line".len(), marks[1]..asked.len()]);
    wait(2500);
    show(Mood::Working, "Transcribing…");
    wait(1300);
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
        l.set(&mut screen, Mood::Live, &text, &[]);
        assert!(blue(&mut l).iter().all(|b| !b));
        l.set(&mut screen, Mood::Live, &text, std::slice::from_ref(&(at..at + 3)));
        let drawn = blue(&mut l);
        let line = l.lines.line(l.lines.ends.len() - 1).to_string();
        let start = line.find("two").unwrap();
        // The fake screen's letters are all 9 wide.
        for (x, b) in drawn.iter().enumerate() {
            let inside = (9 * (start - 1)..9 * (start + 3)).contains(&x);
            assert_eq!(*b, inside, "{x}");
        }
        // A mark that begins in the older line goes on in the newest one.
        l.set(&mut screen, Mood::Live, &text, std::slice::from_ref(&(5..text.len())));
        assert!(l.rows.values().all(|r| !r.blue.is_empty()));
        assert!(blue(&mut l)[..9 * start].iter().all(|b| *b));
        // Right to left, nothing is colored.
        assert!(spans(&mut screen, "שלום עולם", std::slice::from_ref(&(0..8)), 1.0).is_empty());
    }

    #[test]
    fn draws_every_state() {
        for (glass, scale, width) in [(true, 1.0, 1000.0), (true, 2.0, 700.0), (false, 1.25, 1000.0)] {
            let mut screen = Fake(Place { scale, width, glass });
            let mut l = Label::default();
            let long = "слово ".repeat(60);
            for (mood, text) in [(Mood::Listening, "Listening"), (Mood::Live, "one"), (Mood::Live, &long), (Mood::Live, "less"), (Mood::Working, "…"), (Mood::Problem, "No"), (Mood::Live, "")] {
                l.set(&mut screen, mood, text, &[]);
                for _ in 0..60 {
                    l.step(0.016, 1.0);
                    let f = l.draw();
                    assert_eq!(f.pixels.len(), f.w * f.h * 4);
                    assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
                }
                assert_eq!(l.height, l.wanted_height());
                assert!(l.rows.len() <= MAX_LINES + 1);
            }
            l.leaving = true;
            l.step(1.0, 0.0);
            assert!(l.idle());
        }
    }
}
