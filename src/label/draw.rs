//! The picture of the label as it is at this moment: the background, the wave or the sign it turns into, and the words.

use super::paint::*;
use super::*;

/// The wave, which fades out at its ends, and what it is turning into. In pixels around its middle.
struct Stroke {
    points: signs::Line,
    /// How strong it is at each point.
    strength: [f32; signs::POINTS],
    color: Rgb,
}

impl Label {
    pub(super) fn draw(&mut self) -> Frame {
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
