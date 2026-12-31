//! The words at an edge of the screen: no frame, just a soft gradient behind them, and a short line below that moves
//! with the voice, with the language and the key held beside it. The newest line is the larger one, and its last word
//! stays dim while it may still change; the lines before it move up, dim and disappear. The colors, the place, the
//! size and what of this is shown at all are the user's: see `look`.
//!
//! It's drawn here, the same for every system, on a thread of its own so that neither the keys nor the recognition
//! wait for it. The system only turns lines into pictures and puts the result on screen (`Screen`).

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::{Mutex, OnceLock};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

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
pub fn position(place: usize, area: [i32; 4], f: &Frame, scale: f32) -> (i32, i32) {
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

/// The place of the label that is on screen, as it was when it appeared. Its background was made for that place.
static PLACE: AtomicUsize = AtomicUsize::new(Look::FIRST.place);

/// For `position`, so that a change in the settings doesn't move a label that is already there.
#[allow(dead_code)] // until the platforms use it
pub fn shown_place() -> usize {
    PLACE.load(Relaxed)
}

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

/// The words so far, with the parts that will be followed, not typed, in the accent color. `marks` are bytes of `text`, in order:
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
            Some(Some((mood, text, marks))) => label.set(&mut screen, &settings::get().look, mood, &text, &marks),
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
        PLACE.store(label.look.place, Relaxed);
        screen.show(&label.draw());
        std::thread::sleep(Duration::from_secs(1).div_f32(S::FPS as f32).saturating_sub(now.elapsed()));
    }
}

/// The label as it looks once all of it is there, for the settings page. `screen` only measures: its `show` isn't
/// called. `tags` are the language and the key beside the wave, and the wave moves as `time` does, in seconds.
#[allow(dead_code)] // until the settings page uses it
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

/// How long a preview has been on screen, and in what steps; exact in binary, so the same time gives the same picture.
const PREVIEW: f32 = 2.0;
const PREVIEW_STEP: f32 = 1.0 / 64.0;
/// Seconds to appear and to disappear.
const FADE: f32 = 0.16;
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
/// How dense the cloud is in its middle, and how far out (from 0 to 1) it stays that dense.
const CLOUD: f32 = 0.94;
const CORE: f32 = 0.38;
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

type Rgb = [f32; 3];
/// For problems; made darker where it couldn't be seen.
const ORANGE: look::Rgb = [255, 159, 10];

fn rgb(c: look::Rgb) -> Rgb {
    c.map(f32::from)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A cloud that rises from the edge of the screen: half an ellipse standing on that edge, solid in the middle and
/// dissolving towards its rim, so that it looks round rather than like a blurred box. It can be wider than an ellipse:
/// it stays as it is in the middle for `flat` to the sides, or, in a corner, for `flat` from the side of the screen,
/// `right` or left.
fn gradient(w: usize, h: usize, back: Rgb, top: bool, flat: f32, right: Option<bool>) -> Vec<u8> {
    let (middle, ry) = (w as f32 / 2.0, h as f32);
    let mut pixels = Vec::with_capacity(w * h * 4);
    let mut noise = 0x9E37_79B9u32;
    for y in 0..h {
        let from_edge = if top { y as f32 + 0.5 } else { h as f32 - y as f32 - 0.5 };
        let dy = from_edge / ry;
        for x in 0..w {
            let (from, all) = match right {
                None => ((x as f32 + 0.5 - middle).abs(), middle),
                Some(right) => (if right { w as f32 - x as f32 - 0.5 } else { x as f32 + 0.5 }, w as f32),
            };
            let dx = (from - flat).max(0.0) / (all - flat).max(1.0);
            let r = (dx * dx + dy * dy).sqrt();
            let a = CLOUD * smooth(1.0 - (r - CORE) / (1.0 - CORE)).powf(1.4);
            // A little noise, or the gradient would show steps.
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let alpha = (a * 255.0 + (noise >> 24) as f32 / 256.0) as u8;
            pixels.extend([back[2], back[1], back[0]].map(|v| ((v * a + 0.5) as u8).min(alpha)));
            pixels.push(alpha);
        }
    }
    pixels
}

/// A flat box. Its corners are cut here if the picture can be see-through (`radius` over 0), and by the system if not.
fn flat_box(w: usize, h: usize, back: Rgb, radius: f32) -> Vec<u8> {
    let mut pixels = [back[2] as u8, back[1] as u8, back[0] as u8, 255].repeat(w * h);
    let radius = radius.min(w.min(h) as f32 / 2.0);
    let corner = radius.ceil() as usize;
    for y in (0..h).filter(|y| *y < corner || *y + corner >= h) {
        for x in (0..w).filter(|x| *x < corner || *x + corner >= w) {
            let past = |at: usize, len: usize| (radius - (at as f32 + 0.5).min(len as f32 - at as f32 - 0.5)).max(0.0);
            let cover = (radius + 0.5 - past(x, w).hypot(past(y, h))).clamp(0.0, 1.0);
            pixels[(y * w + x) * 4..][..4].iter_mut().for_each(|p| *p = (*p as f32 * cover + 0.5) as u8);
        }
    }
    pixels
}

/// How strong a line is that is `up` lines above the bottom one, with `most` lines to be seen. It fades out on its way
/// above those.
fn strength(up: f32, most: usize, older: [f32; 2]) -> f32 {
    let steps = [1.0, older[0], older[1]];
    let last = most - 1;
    if up < 0.0 {
        1.0 + up
    } else if up < last as f32 {
        let i = up as usize;
        steps[i] + (steps[i + 1] - steps[i]) * (up - i as f32)
    } else {
        steps[last] * (1.0 - (up - last as f32) * 1.25)
    }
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

    fn set(&mut self, screen: &mut impl Screen, look: &Look, mood: Mood, text: &str, marks: &[Range<usize>]) {
        let place = screen.place();
        let fresh = self.idle();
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
        if fresh || moved || self.mood != Some(mood) {
            let (language, key) = TAGS.lock().unwrap_or_else(|e| e.into_inner()).clone();
            self.tag(screen, s, [&language, &key]);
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
            (self.opacity, self.level) = (0.0, 0.0);
            self.heard.clear();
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
        let s = self.unit(place);
        let theme = self.look.theme();
        let [back, text, pale] = [theme.back, theme.text, theme.pale].map(rgb);
        let accent = rgb(self.look.accent());
        let color = if self.mood == Some(Mood::Problem) { rgb(look::readable(ORANGE, theme.back)) } else { accent };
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
        let mut blend = |x: usize, y: usize, rgb: Rgb, a: f32| {
            let p = &mut px[(y * w + x) * 4..][..4];
            for (p, v) in p.iter_mut().zip([rgb[2], rgb[1], rgb[0], 255.0]) {
                *p = (*p as f32 + (v - *p as f32) * a + 0.5) as u8;
            }
        };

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
                        blend(xx as usize, yy as usize, pale, a * 0.75);
                    }
                }
            }
        }

        // The lines. The older ones are dimmer, and fade out on their way up.
        let sweep = self.mood != Some(Mood::Live) && self.mood != Some(Mood::Problem);
        for (i, r) in &self.rows {
            let up = self.bottom - *i as f32;
            let strength = strength(up, self.most(), older).max(0.0) * smooth(r.opacity);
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
                let ink: Rgb = if followed { accent } else { std::array::from_fn(|c| text[c] + (pale[c] - text[c]) * tint) };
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
        Frame { w, h, pixels: px, edges: [e_left, above, e_right, below].map(|v| v as usize), radius: RADIUS * s }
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
    // A request and a command change color.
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
                let (x, y) = position(place, area, &full, scale);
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
        for look in [Look::FIRST, Look { theme: 3, size: 3, lines: 3, place: 2, ..Look::FIRST }, Look { solid: true, wave: false, ..Look::FIRST }] {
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
            let f = preview(&mut screen, &Look { theme, lines, ..Look::FIRST }, &text, &[], ["", ""], 3.0);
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
