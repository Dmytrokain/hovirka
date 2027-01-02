//! The icon in the tray or the menu bar, drawn here so that it can move: brackets with a wave, which is still while the
//! app waits, lively while it listens, and a spark while a service rewrites.

use crate::look::Rgb;

/// The accents for a dark bar and, deeper, for a light one.
const BLUE: [Rgb; 2] = [[0x5A, 0xC8, 0xFA], [0x00, 0x67, 0xC0]];
const ORANGE: [Rgb; 2] = [[0xFF, 0x8F, 0x45], [0xD4, 0x56, 0x0C]];

/// Widths of the lines, in the units of the drawing below.
const FRAME: f32 = 1.7;
const INNER: f32 = 1.6;
/// The drawing is on a square of 24; this much of each side is empty and cut off, so that it fills the icon.
const EDGE: f32 = 3.0;

type Point = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Idle,
    Listening,
    /// The text is being recognized.
    Thinking,
    /// A service is rewriting.
    Ai,
    Paused,
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
impl State {
    /// Whether its picture changes with time.
    pub fn moves(self) -> bool {
        matches!(self, State::Listening | State::Thinking | State::Ai)
    }
}

/// Puts a red dot in the upper right of a picture from `draw`: a conversation is being recorded.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn dot(pixels: &mut [u8], size: usize) {
    const RED: Rgb = [255, 92, 92];
    let radius = size as f32 * 0.21;
    // A see-through rim keeps it apart from the drawing under it.
    let rim = (size as f32 / 20.0).max(1.0);
    let center = [size as f32 - radius, radius];
    for (i, p) in pixels.chunks_exact_mut(4).enumerate() {
        let far = ((i % size) as f32 + 0.5 - center[0]).hypot((i / size) as f32 + 0.5 - center[1]);
        let cleared = (radius + rim + 0.5 - far).clamp(0.0, 1.0);
        if cleared == 0.0 {
            continue;
        }
        let red = (radius + 0.5 - far).clamp(0.0, 1.0);
        let under = p[3] as f32 / 255.0 * (1.0 - cleared);
        let alpha = red + under * (1.0 - red);
        if alpha > 0.0 {
            for (c, r) in p.iter_mut().zip(RED) {
                *c = (*c as f32 + (r as f32 - *c as f32) * red / alpha).round() as u8;
            }
        }
        p[3] = (alpha * 255.0).round() as u8;
    }
}

/// `size` by `size` pixels: red, green, blue and alpha, the colors not multiplied by alpha. `ink` is for the brackets,
/// white on a dark bar and black on a light one. `time` in seconds.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn draw(size: usize, state: State, time: f32, ink: Rgb) -> Vec<u8> {
    let scale = size as f32 / (24.0 - 2.0 * EDGE);
    let at = |p: Point| p.map(|v| (v - EDGE) * scale);
    // The straight lines lie on whole pixels, or they would be a blur at 16.
    let thick = (FRAME * scale).round().max(1.0);
    let snap = |v: f32| (v - thick / 2.0 + 0.5).floor() + thick / 2.0;
    let left = [[7.5, 5.0], [5.0, 5.0], [5.0, 19.0], [7.5, 19.0]].map(|p| at(p).map(snap));
    let right = left.map(|[x, y]| [size as f32 - x, y]);
    let slash = [at([4.0, 20.0]), at([20.0, 4.0])];
    let mut frame: Vec<(&[Point], f32)> = vec![(&left, thick), (&right, thick)];
    if state == State::Paused {
        frame.push((&slash, FRAME * scale));
    }

    let dark_bar = ink.iter().map(|&v| v as u32).sum::<u32>() > 3 * 127;
    let accent = |c: [Rgb; 2]| c[!dark_bar as usize];
    let (inner, color): (Vec<Point>, Rgb) = match state {
        State::Ai => (spark(time), accent(ORANGE)),
        State::Listening => (wave(2.4 + 1.2 * (time / 0.26).sin(), time / 0.11), accent(BLUE)),
        _ => (wave(1.3, 0.0), ink),
    };
    let inner: Vec<Point> = inner.into_iter().map(at).collect();
    let opacity = match state {
        // It stays dimmer than at rest all the way through its pulse.
        State::Thinking => 0.6 + 0.2 * (time / 0.26).cos(),
        State::Paused => 0.6,
        _ => 1.0,
    };

    let mut pixels = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let p = [x as f32 + 0.5, y as f32 + 0.5];
            let under = frame.iter().map(|&(line, width)| cover(p, line, width)).fold(0.0, f32::max);
            // The inside lies over the brackets.
            let over = cover(p, &inner, (INNER * scale).max(1.5));
            let alpha = over + under * (1.0 - over);
            let share = if alpha > 0.0 { over / alpha } else { 0.0 };
            pixels.extend([0, 1, 2].map(|i| (ink[i] as f32 + (color[i] as f32 - ink[i] as f32) * share).round() as u8));
            pixels.push((alpha * opacity * 255.0).round() as u8);
        }
    }
    pixels
}

/// Two waves across the middle, `height` to each side.
fn wave(height: f32, phase: f32) -> Vec<Point> {
    (0..=24).map(|i| i as f32 / 24.0).map(|x| [8.0 + 8.0 * x, 12.0 - height * (12.6 * x - phase).sin()]).collect()
}

/// A star with four tips, which breathes and turns a little.
fn spark(time: f32) -> Vec<Point> {
    let r = 13.0 * (1.0 + 0.14 * (time / 0.19).sin());
    let (sin, cos) = (0.35 * (time / 0.42).sin()).sin_cos();
    let point = |i: usize| {
        let a = i as f32 / 60.0 * std::f32::consts::TAU;
        let (x, y) = (r * a.cos().powi(3), r * a.sin().powi(3));
        [12.0 + 0.3 * (x * cos - y * sin), 12.0 + 0.36 * (x * sin + y * cos)]
    };
    (0..=60).map(point).collect()
}

/// How much of the pixel at `p` a line with round ends covers, from 0 to 1.
fn cover(p: Point, line: &[Point], width: f32) -> f32 {
    let far = line.windows(2).map(|s| {
        let (a, b) = (s[0], s[1]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let along = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(f32::EPSILON);
        let along = along.clamp(0.0, 1.0);
        (p[0] - a[0] - d[0] * along).hypot(p[1] - a[1] - d[1] * along)
    });
    (width / 2.0 + 0.5 - far.fold(f32::MAX, f32::min)).clamp(0.0, 1.0)
}
