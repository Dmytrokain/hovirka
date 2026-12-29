//! The label near the bottom of the screen: a dark glass pill with a glowing edge, and bars that move with the voice.
//!
//! It's drawn here, the same for every system, on a thread of its own so that neither the keys nor the recognition
//! wait for it. The system only measures text and puts the finished picture on screen (`Screen`).

use std::sync::OnceLock;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::audio;

/// Long text shows at most this many lines: the latest ones.
pub const MAX_LINES: usize = 3;
/// More than fits in those lines, so that measuring stays quick in long dictations.
const MAX_CHARS: usize = 400;
const FADE: f32 = 0.13;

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

/// Text as coverage: 0 is empty, 255 is full.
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
    /// Whether the picture can be see-through. If not, the label has hard edges and no glow.
    pub glass: bool,
}

/// A finished picture: blue, green, red and alpha, with the colors already multiplied by alpha.
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub pixels: Vec<u8>,
    /// From the picture's edge to the pill.
    pub margin: usize,
    /// Of the corners, for systems that have to cut the shape out.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub radius: f32,
    /// How many pixels above its resting place; negative while it rises there.
    pub lift: i32,
}

pub trait Screen {
    const FPS: u32;
    /// Finds the screen the user is working on. Called whenever the text changes.
    fn place(&mut self) -> Place;
    /// How many lines a text takes when wrapped to `width` pixels.
    fn lines(&mut self, text: &str, width: f32, scale: f32) -> usize;
    fn text(&mut self, text: &str, width: f32, scale: f32) -> Mask;
    fn show(&mut self, frame: &Frame);
    fn hide(&mut self);
}

static LABEL: OnceLock<Sender<Option<(Mood, String)>>> = OnceLock::new();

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
    _ = LABEL.get().map(|l| l.send(Some((mood, text.into()))));
}

pub fn hide() {
    _ = LABEL.get().map(|l| l.send(None));
}

fn run<S: Screen>(mut screen: S, rx: Receiver<Option<(Mood, String)>>) {
    let mut pill = Pill::default();
    let mut last = Instant::now();
    loop {
        // Nothing runs while the label is hidden.
        let mut msg = if pill.idle() {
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
            Some(Some((mood, text))) => pill.set(&mut screen, mood, &text),
            Some(None) => pill.leaving = true,
            None => {}
        }
        let now = Instant::now();
        pill.step((now - last).as_secs_f32().min(0.1), audio::level());
        last = now;
        if pill.idle() {
            screen.hide();
            continue;
        }
        screen.show(&pill.draw());
        std::thread::sleep(Duration::from_secs(1).div_f32(S::FPS as f32).saturating_sub(now.elapsed()));
    }
}

/// The end of the text, as much as fits. Cuts between words, or anywhere in languages without spaces.
fn tail(text: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    let count = text.chars().count();
    if count <= MAX_CHARS && fits(text) {
        return text.into();
    }
    let from = text.char_indices().nth(count.saturating_sub(MAX_CHARS)).map_or(0, |c| c.0);
    let end = &text[from..];
    let mut starts: Vec<usize> = end.match_indices(' ').map(|m| m.0 + 1).collect();
    if starts.len() * 20 < end.chars().count() {
        starts = end.char_indices().skip(1).map(|c| c.0).collect();
    }
    let first = starts.partition_point(|&s| !fits(&format!("…{}", &end[s..])));
    format!("…{}", &end[*starts.get(first).or(starts.last()).unwrap_or(&0)..])
}

const BARS: usize = 5;
// In units of 1/96 inch.
const PAD_X: f32 = 20.0;
const PAD_Y: f32 = 11.0;
const BAR: f32 = 3.0;
const BAR_GAP: f32 = 3.0;
const BAR_HEIGHT: f32 = 22.0;
const TEXT_X: f32 = PAD_X + BARS as f32 * BAR + (BARS - 1) as f32 * BAR_GAP + 13.0;
const RADIUS: f32 = 23.0;
const GLOW: f32 = 22.0;

type Rgb = [f32; 3];
const BODY: Rgb = [13.0, 15.0, 25.0];
/// The edge's colors go round in a circle.
const NEON: [Rgb; 4] = [[45.0, 212.0, 238.0], [79.0, 124.0, 255.0], [150.0, 80.0, 250.0], [235.0, 90.0, 225.0]];
const WARM: [Rgb; 4] = [[255.0, 176.0, 66.0], [255.0, 120.0, 80.0], [255.0, 84.0, 104.0], [255.0, 120.0, 80.0]];

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The color at `at`, where 0 and 1 are the same place.
fn color(colors: &[Rgb; 4], at: f32) -> Rgb {
    let x = at.rem_euclid(1.0) * 4.0;
    let i = x as usize % 4;
    mix(colors[i], colors[(i + 1) % 4], x.fract())
}

#[derive(Default)]
struct Pill {
    place: Option<Place>,
    mood: Option<Mood>,
    shown: String,
    mask: Mask,
    /// The pill's size now; it glides to the size the text needs.
    size: [f32; 2],
    opacity: f32,
    leaving: bool,
    time: f32,
    /// Where the colors are on their way round the edge.
    turn: f32,
    level: f32,
}

impl Pill {
    fn idle(&self) -> bool {
        self.mood.is_none() || (self.leaving && self.opacity <= 0.0)
    }

    fn set(&mut self, screen: &mut impl Screen, mood: Mood, text: &str) {
        let place = screen.place();
        let s = place.scale;
        let width = (700.0 * s).min(place.width * 0.9 - (TEXT_X + PAD_X) * s).max(50.0);
        let shown = tail(text, |t| screen.lines(t, width, s) <= MAX_LINES);
        let moved = self.place.is_none_or(|p| p.scale != s || p.width != place.width);
        if shown != self.shown || moved {
            self.mask = screen.text(&shown, width, s);
            self.shown = shown;
        }
        let fresh = self.idle();
        (self.place, self.mood, self.leaving) = (Some(place), Some(mood), false);
        if fresh || moved {
            self.size = self.wanted();
        }
        if fresh {
            (self.opacity, self.level) = (0.0, 0.0);
        }
    }

    fn wanted(&self) -> [f32; 2] {
        let s = self.place.map_or(1.0, |p| p.scale);
        [self.mask.w as f32 + (TEXT_X + PAD_X) * s, (self.mask.h as f32 + 2.0 * PAD_Y * s).max(2.0 * RADIUS * s)]
    }

    fn step(&mut self, dt: f32, level: f32) {
        let Some(place) = self.place else { return };
        let wanted = self.wanted();
        let near = 1.0 - (-dt / 0.055).exp();
        for (now, to) in self.size.iter_mut().zip(wanted) {
            *now += (to - *now) * near;
            if (to - *now).abs() < 0.5 {
                *now = to;
            }
        }
        let fade = if place.glass { dt / FADE } else { 1.0 };
        self.opacity = (self.opacity + if self.leaving { -fade } else { fade }).clamp(0.0, 1.0);
        // Quick to rise, slow to fall.
        let level = if matches!(self.mood, Some(Mood::Listening | Mood::Live)) { level } else { 0.0 };
        self.level += (level - self.level) * (1.0 - (-dt / if level > self.level { 0.03 } else { 0.14 }).exp());
        self.time += dt;
        self.turn += dt * if self.mood == Some(Mood::Working) { 0.9 } else { 0.16 + 0.25 * self.level };
    }

    /// A bar's height, 0 to 1.
    fn bar(&self, i: usize) -> f32 {
        let (t, i) = (self.time, i as f32);
        match self.mood {
            Some(Mood::Problem) => 0.12,
            Some(Mood::Working) => 0.2 + 0.6 * (0.5 + 0.5 * (t * 9.0 - i * 1.1).sin()).powi(2),
            _ => {
                let middle = 1.0 - 0.22 * (i - (BARS as f32 - 1.0) / 2.0).abs();
                let dance = 0.62 + 0.38 * (t * (8.0 + 1.7 * i) + i * 2.1).sin();
                let breath = 0.05 * (t * 3.0 - i * 0.7).sin();
                (0.18 + breath + 0.95 * self.level * middle * dance).clamp(0.12, 1.0)
            }
        }
    }

    fn draw(&self) -> Frame {
        let place = self.place.unwrap();
        let s = place.scale;
        let colors = if self.mood == Some(Mood::Problem) { &WARM } else { &NEON };
        let margin = if place.glass { (GLOW * s).ceil() as usize } else { 0 };
        let [pw, ph] = self.size.map(f32::round);
        let (w, h) = (pw as usize + 2 * margin, ph as usize + 2 * margin);
        let radius = (RADIUS * s).min(ph / 2.0);
        let mut px = vec![0f32; w * h * 4];
        let glow = 0.30 + 0.45 * self.level;
        let line = 1.4 * s;
        // Going round the edge, along the top and back along the bottom.
        let round: [Vec<Rgb>; 2] = [0.0, 1.0].map(|bottom| {
            (0..w).map(|x| { let u = x as f32 / w as f32 / 2.0; color(colors, if bottom > 0.0 { 1.0 - u } else { u } - self.turn) }).collect()
        });

        for y in 0..h {
            let cy = y as f32 + 0.5 - margin as f32;
            let qy = (cy - ph / 2.0).abs() - ph / 2.0 + radius;
            let edge = &round[(cy > ph / 2.0) as usize];
            // Lighter towards the top, like glass.
            let body = mix(BODY, [38.0, 42.0, 66.0], 0.55 * (1.0 - cy / ph).clamp(0.0, 1.0).powi(2));
            for x in 0..w {
                let qx = (x as f32 + 0.5 - margin as f32 - pw / 2.0).abs() - pw / 2.0 + radius;
                // Distance to the pill's edge, negative inside.
                let d = if qx > 0.0 && qy > 0.0 { (qx * qx + qy * qy).sqrt() } else { qx.max(qy) } - radius;
                let p = &mut px[(y * w + x) * 4..][..4];
                let (rgb, a) = if d < -10.0 * s {
                    (body, 0.93)
                } else if d < 1.0 {
                    let inside = if place.glass { (0.5 - d).clamp(0.0, 1.0) } else { 1.0 };
                    let rim = (1.0 - ((d + line / 2.0).abs() - line / 2.0).max(0.0)).clamp(0.0, 1.0);
                    let inner = (1.0 + d / (10.0 * s)).clamp(0.0, 1.0).powi(2) * (0.10 + 0.25 * self.level);
                    let t = (rim * 0.9).max(inner);
                    let outside = (1.0 - inside) * glow;
                    (mix(body, edge[x], t), (inside * (0.93 + 0.07 * rim)).max(outside))
                } else if d < margin as f32 {
                    (edge[x], glow * (1.0 - d / margin as f32).powi(3))
                } else {
                    continue;
                };
                let a = if place.glass { a } else { 1.0 };
                p.copy_from_slice(&[rgb[2] * a, rgb[1] * a, rgb[0] * a, a]);
            }
        }

        let mut blend = |x: usize, y: usize, rgb: Rgb, a: f32| {
            let p = &mut px[(y * w + x) * 4..][..4];
            for (p, v) in p.iter_mut().zip([rgb[2], rgb[1], rgb[0], 1.0]) {
                *p += (v - *p) * a;
            }
        };

        // Bars
        let half = BAR * s / 2.0;
        for i in 0..BARS {
            let cx = margin as f32 + PAD_X * s + half + i as f32 * (BAR + BAR_GAP) * s;
            let cy = margin as f32 + ph / 2.0;
            let reach = (self.bar(i) * BAR_HEIGHT * s / 2.0 - half).max(0.0);
            let rgb = mix(color(colors, i as f32 * 0.12 - self.time * 0.1), [255.0; 3], 0.15);
            for y in (cy - reach - half - 1.0) as usize..=(cy + reach + half + 1.0) as usize {
                for x in (cx - half - 1.0) as usize..=(cx + half + 1.0) as usize {
                    let dy = ((y as f32 + 0.5 - cy).abs() - reach).max(0.0);
                    let d = (x as f32 + 0.5 - cx).hypot(dy) - half;
                    if y < h && x < w {
                        blend(x, y, rgb, (0.5 - d).clamp(0.0, 1.0));
                    }
                }
            }
        }

        // Text. While the pill is still growing, its end is hidden softly at the right and its beginning at the top.
        let left = margin + (TEXT_X * s) as usize;
        let bottom = margin as f32 + ph - ((self.wanted()[1] - self.mask.h as f32) / 2.0).floor();
        let top = bottom as isize - self.mask.h as isize;
        let right = margin as f32 + pw - 8.0 * s;
        let sweep = matches!(self.mood, Some(Mood::Listening | Mood::Working));
        for x in 0..self.mask.w {
            let at = (left + x) as f32;
            let seen = ((right - at) / (12.0 * s)).clamp(0.0, 1.0);
            // A light that passes over the text while there's nothing to read yet.
            let light = if sweep {
                let band = ((at / (150.0 * s) - self.time * 0.9).rem_euclid(2.0) - 1.0).abs();
                0.62 + 0.38 * (1.0 - band * 2.2).max(0.0)
            } else {
                1.0
            };
            for y in 0..self.mask.h {
                let a = self.mask.alpha[y * self.mask.w + x];
                let yy = top + y as isize;
                if a > 0 && left + x < w && yy >= margin as isize + (4.0 * s) as isize && (yy as usize) < h {
                    blend(left + x, yy as usize, [244.0, 246.0, 255.0], a as f32 / 255.0 * seen * light);
                }
            }
        }

        let o = self.opacity;
        let pixels = px.chunks_exact(4).flat_map(|p| [p[0] * o, p[1] * o, p[2] * o, p[3] * o * 255.0].map(|v| (v + 0.5) as u8)).collect();
        Frame { w, h, pixels, margin, radius, lift: if place.glass { ((o - 1.0) * 10.0 * s) as i32 } else { 0 } }
    }
}

/// Shows every state for a moment, with a made-up voice. For checking how it looks.
#[cfg(not(target_os = "macos"))]
pub fn demo() {
    let wait = |ms: u64| {
        for i in 0..ms / 30 {
            audio::set_level(0.25 * (i as f32 * 0.35).sin().abs() * (0.4 + 0.6 * (i as f32 * 0.07).sin().abs()));
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    show(Mood::Listening, "Listening · Ukrainian");
    wait(1500);
    let words: Vec<&str> = "Оскільки на день можна було здобути лише вісімнадцять медалей, низка країн не змогла піднятися на п'єдестал. Але кожна з них усе одно привезла додому щось важливе, і про це варто розповісти окремо, бо такі історії запам'ятовуються надовше за цифри.".split(' ').collect();
    for n in 1..=words.len() {
        show(Mood::Live, &words[..n].join(" "));
        wait(130);
    }
    wait(700);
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

    #[test]
    fn keeps_the_end_of_long_text() {
        let short = |n: usize| move |t: &str| t.chars().count() <= n;
        assert_eq!(tail("one two three", short(20)), "one two three");
        assert_eq!(tail("one two three", short(10)), "…two three");
        assert_eq!(tail("one two three", short(9)), "…three");
        assert_eq!(tail("one two three", short(1)), "…three");
        assert_eq!(tail("", short(5)), "");
        let no_spaces = "私は妹やその友人とはぐれてしまったのですが途中で車いすに乗った";
        assert_eq!(tail(no_spaces, short(6)), "…すに乗った");
        let long = "слово ".repeat(5000);
        assert!(tail(&long, short(100)).chars().count() <= 100);
    }

    #[test]
    fn colors_never_exceed_alpha() {
        for (glass, scale) in [(true, 1.0), (true, 2.0), (false, 1.25)] {
            let mask = Mask { w: 90, h: 20, alpha: vec![200; 1800] };
            let mut p = Pill { place: Some(Place { scale, width: 1000.0, glass }), mood: Some(Mood::Live), mask, ..Default::default() };
            p.size = [60.0, 46.0];
            for _ in 0..30 {
                p.step(0.016, 1.0);
                let f = p.draw();
                assert_eq!(f.pixels.len(), f.w * f.h * 4);
                assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
            }
            assert_eq!(p.size, p.wanted());
        }
    }
}
