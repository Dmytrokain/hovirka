//! The card that tells the user the app is on, for a moment as it starts: by the tray icon, so that they know where to
//! find it. The brackets of the logo open, the wave runs through, and it flashes once.

use super::paint::*;
use super::{Frame, Screen};
use crate::look::{self, Look};

/// Seconds: to come in, and when it has begun and finished leaving.
const IN: f32 = 0.36;
const OUT: f32 = 3.5;
const GONE: f32 = 3.95;
/// Of the brackets, the wave and the flash: from when to when.
const OPEN: (f32, f32) = (0.3, 0.9);
const RUN: (f32, f32) = (0.7, 1.6);
const FLASH: (f32, f32) = (1.2, 2.4);
// In units of 1/96 inch.
const WIDTH: f32 = 292.0;
const HEIGHT: f32 = 74.0;
const RADIUS: f32 = 12.0;
/// Between the card and the edges of the screen, and how far it moves as it comes in.
const GAP: f32 = 14.0;
const RISE: f32 = 14.0;
/// Around the logo, and its size.
const PAD: f32 = 15.0;
const LOGO: f32 = 44.0;
const SHADOW: f32 = 22.0;
/// The sizes of the two lines, against the label's text.
const TITLE: f32 = 0.79;
const NOTE: f32 = 0.68;
/// The logo's own colors: see res/icon.svg.
const LOGO_BACK: [Rgb; 2] = [[34.0, 54.0, 110.0], [10.0, 20.0, 48.0]];
const LOGO_WAVE: Rgb = [90.0, 200.0, 250.0];

pub(super) struct Card {
    size: [usize; 2],
    /// Pixels per unit.
    s: f32,
    /// Around the card, for its shadow.
    margin: f32,
    /// How much closer to the edges of the screen it is than the words would be.
    closer: f32,
    top: bool,
    accent: Rgb,
    /// Everything that doesn't move.
    picture: Vec<u8>,
    time: f32,
    /// Nothing is animated: it's there at once, as it would be after all has moved, and then gone.
    pub(super) still: bool,
}

/// How far a point is outside a box with round corners; negative inside.
fn outside([x, y]: [f32; 2], [left, top, w, h]: [f32; 4], radius: f32) -> f32 {
    let dx = (x - left - w / 2.0).abs() - w / 2.0 + radius;
    let dy = (y - top - h / 2.0).abs() - h / 2.0 + radius;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// How far a point is from a line through these points.
fn from_line([x, y]: [f32; 2], line: &[[f32; 2]]) -> f32 {
    let one = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((x - a[0]) * dx + (y - a[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
        (x - a[0] - t * dx).hypot(y - a[1] - t * dy)
    };
    line.windows(2).map(|w| one(w[0], w[1])).fold(f32::MAX, f32::min)
}

/// How much of something with these times is done, from 0 to 1.
fn part(time: f32, (from, to): (f32, f32)) -> f32 {
    ((time - from) / (to - from)).clamp(0.0, 1.0)
}

impl Card {
    pub(super) fn new(screen: &mut impl Screen, look: &Look, title: &str, note: &str) -> Card {
        let (place, top) = screen.tray();
        // As large as the user's words, but not smaller than usual.
        let s = place.scale * look::SIZES.get(look.size).unwrap_or(&1.0).max(1.0);
        let theme = look.theme();
        let [back, text, pale] = [theme.back, theme.text, theme.pale].map(rgb);
        let margin = if place.glass { (SHADOW * s).round() } else { 0.0 };
        let lines = [(screen.line(title, s * TITLE), text), (screen.line(note, s * NOTE), pale)];
        let left = (2.0 * PAD + LOGO - 1.0) * s;
        let most = place.width - 2.0 * GAP * place.scale;
        let wide = (WIDTH * s).max(left + lines.iter().map(|l| l.0.w).max().unwrap_or(0) as f32 + PAD * s).min(most).round();
        let tall = (HEIGHT * s).round();
        let (w, h) = ((wide + 2.0 * margin) as usize, (tall + 2.0 * margin) as usize);
        let card = [margin, margin, wide, tall];
        let mut still = vec![0; w * h * 4];
        for (i, p) in still.chunks_exact_mut(4).enumerate() {
            let at = [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
            let out = outside(at, card, RADIUS * s);
            // The system cuts the corners where the picture can't be see-through.
            let cover = if place.glass { (0.5 - out).clamp(0.0, 1.0) } else { 1.0 };
            if place.glass {
                let far = outside([at[0], at[1] - 4.0 * s], card, RADIUS * s).max(0.0);
                p[3] = (0.35 * smooth(1.0 - far / (margin - 4.0 * s)).powi(2) * 255.0) as u8;
            }
            mix(p, back, cover);
            // A thin edge, seen on a background of the same color.
            mix(p, pale, 0.16 * cover * (1.0 - (out + 0.5 * s).abs() / (0.5 * s + 0.5)).clamp(0.0, 1.0));
        }
        // The two lines, one above the other in the middle.
        let gap = -2.0 * s;
        let mut y = margin + (tall - lines.iter().map(|l| l.0.h as f32).sum::<f32>() - gap) / 2.0;
        for (mask, ink) in &lines {
            for (i, a) in mask.alpha.iter().enumerate().filter(|(_, a)| **a > 0) {
                let (x, y) = ((margin + left) as usize + i % mask.w, y.round() as usize + i / mask.w);
                // A long name of a key on a narrow screen ends at the edge.
                if (x as f32) < margin + wide - PAD * s / 2.0 && y < h {
                    mix(&mut still[(y * w + x) * 4..][..4], *ink, *a as f32 / 255.0);
                }
            }
            y += mask.h as f32 + gap;
        }
        Card { size: [w, h], s, margin, closer: (super::GAP * place.scale).round() - (GAP * place.scale).round(), top, accent: rgb(look.accent()), picture: still, time: 0.0, still: false }
    }

    /// False once it's over.
    pub(super) fn step(&mut self, dt: f32) -> bool {
        self.time += dt;
        self.time < if self.still { OUT } else { GONE }
    }

    pub(super) fn draw(&self) -> Frame {
        // Still, it shows the moment when everything has moved and nothing has begun to leave.
        let ([w, h], s, t) = (self.size, self.s, if self.still { OUT } else { self.time });
        let mut px = self.picture.clone();
        let size = LOGO * s;
        let logo = [self.margin + PAD * s, (h as f32 - size) / 2.0, size, size];
        let flash = part(t, FLASH);
        // The icon's drawing, on a grid of 24.
        let unit = size * 0.78 / 24.0;
        let opened = 1.0 - (1.0 - part(t, OPEN)).powi(3);
        let moved = 5.0 * (1.0 - opened);
        let bracket = |side: f32| [[4.5, -7.0], [7.0, -7.0], [7.0, 7.0], [4.5, 7.0]].map(|[x, y]| [side * (x - moved), y]);
        let brackets = [bracket(-1.0), bracket(1.0)];
        let run = smooth(part(t, RUN));
        // Four arcs, up and down.
        let wave: Vec<[f32; 2]> = (0..=(32.0 * run) as usize)
            .map(|i| i as f32 / 8.0)
            .map(|x| [2.0 * x - 4.0, 5.2 * x.fract() * (1.0 - x.fract()) * if x as usize % 2 == 0 { -1.0 } else { 1.0 }])
            .collect();
        let reach = 7.0 * s;
        let range = |from: f32, most: usize| (from - reach - 1.0).max(0.0) as usize..((from + size + reach + 1.0) as usize).min(most);
        for y in range(logo[1], h) {
            for x in range(logo[0], w) {
                let p = &mut px[(y * w + x) * 4..][..4];
                let at = [x as f32 + 0.5, y as f32 + 0.5];
                let out = outside(at, logo, 0.23 * size);
                if flash > 0.0 && flash < 1.0 {
                    mix(p, self.accent, 0.55 * (1.0 - flash) * (reach * flash - out + 0.5).clamp(0.0, 1.0));
                }
                let cover = (0.5 - out).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let down = (at[1] - logo[1]) / size;
                mix(p, std::array::from_fn(|c| LOGO_BACK[0][c] + (LOGO_BACK[1][c] - LOGO_BACK[0][c]) * down), cover);
                mix(p, [255.0; 3], 0.12 * cover * (1.0 - (out + 0.5 * s).abs() / (0.5 * s + 0.5)).clamp(0.0, 1.0));
                let grid = [(at[0] - logo[0] - size / 2.0) / unit, (at[1] - logo[1] - size / 2.0) / unit];
                let line = |points: &[[f32; 2]], thick: f32| (0.5 + (thick / 2.0 - from_line(grid, points)) * unit).clamp(0.0, 1.0);
                mix(p, [255.0; 3], brackets.iter().map(|b| line(b, 1.8)).fold(0.0, f32::max));
                if wave.len() > 1 {
                    mix(p, LOGO_WAVE, line(&wave, 1.6));
                }
            }
        }
        let shown = smooth(t / IN) * (1.0 - part(t, (OUT, GONE)));
        if shown < 1.0 {
            px.iter_mut().for_each(|p| *p = (*p as f32 * shown) as u8);
        }
        // It comes from the edge it is at.
        let rise = RISE * s * (1.0 - part(t, (0.0, IN))).powi(3);
        let near = |more: f32| (self.margin + self.closer + more).round() as usize;
        let far = self.margin as usize;
        let (above, below) = if self.top { (near(rise), far) } else { (far, near(rise)) };
        Frame { w, h, pixels: px, edges: [far, above, near(0.0), below], radius: RADIUS * s, place: if self.top { 2 } else { 5 } }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Mask, Place, position};
    use super::*;

    struct Fake(Place, bool);
    impl Screen for Fake {
        const FPS: u32 = 60;
        fn place(&mut self) -> Place { self.0 }
        fn tray(&mut self) -> (Place, bool) { (self.0, self.1) }
        fn width(&mut self, text: &str, scale: f32) -> f32 { text.chars().count() as f32 * 9.0 * scale }
        fn line(&mut self, text: &str, scale: f32) -> Mask {
            let (w, h) = (self.width(text, scale) as usize, (26.0 * scale) as usize);
            Mask { w, h, alpha: vec![200; w * h] }
        }
        fn show(&mut self, _: &Frame) {}
        fn hide(&mut self) {}
    }

    /// In every look, on any screen, the card stays on it, and is over in a few seconds.
    #[test]
    fn stays_in_its_corner_and_goes() {
        for (scale, width, glass, top) in [(1.0, 1920.0, true, false), (2.0, 1400.0, true, true), (1.25, 300.0, false, true)] {
            for theme in 0..look::THEMES.len() {
                let look = Look { theme, size: theme % 4, ..Look::FIRST };
                let mut card = Card::new(&mut Fake(Place { scale, width, glass }, top), &look, "Hovirka is on", "Hold Ctrl + Shift + Right Alt to speak");
                let mut frames = 0;
                loop {
                    let f = card.draw();
                    assert_eq!(f.pixels.len(), f.w * f.h * 4);
                    assert!(f.pixels.chunks_exact(4).all(|c| c[..3].iter().all(|v| *v <= c[3])));
                    let (x, y) = position([0, 0, width as i32, 900], &f, scale);
                    let (margin, gap) = (card.margin as i32, (GAP * scale).round() as i32);
                    assert!(x + margin >= 0);
                    assert_eq!(x + f.w as i32 - margin, width as i32 - gap);
                    // Never further in than where it rests, and never off the screen by more than it rises.
                    let from_edge = if top { y + margin } else { 900 - (y + f.h as i32 - margin) };
                    assert!((gap - (RISE * card.s).ceil() as i32..=gap).contains(&from_edge), "{from_edge}");
                    frames += 1;
                    if !card.step(1.0 / 60.0) {
                        break;
                    }
                }
                assert!((180..300).contains(&frames));
            }
        }
    }
}
