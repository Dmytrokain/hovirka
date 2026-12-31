//! The label's backgrounds, pixel by pixel, and how strong its lines are.

use crate::look;

/// How dense the cloud is in its middle, and how far out (from 0 to 1) it stays that dense.
pub(super) const CLOUD: f32 = 0.94;

pub(super) const CORE: f32 = 0.38;

pub(super) type Rgb = [f32; 3];

pub(super) fn rgb(c: look::Rgb) -> Rgb {
    c.map(f32::from)
}

pub(super) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Mixes a color into a finished pixel, which may be see-through.
pub(super) fn mix(p: &mut [u8], c: Rgb, a: f32) {
    for (p, v) in p.iter_mut().zip([c[2], c[1], c[0], 255.0]) {
        *p = (*p as f32 + (v - *p as f32) * a + 0.5) as u8;
    }
}

/// A cloud that rises from the edge of the screen: half an ellipse standing on that edge, solid in the middle and
/// dissolving towards its rim, so that it looks round rather than like a blurred box. It can be wider than an ellipse:
/// it stays as it is in the middle for `flat` to the sides, or, in a corner, for `flat` from the side of the screen,
/// `right` or left.
pub(super) fn gradient(w: usize, h: usize, back: Rgb, top: bool, flat: f32, right: Option<bool>) -> Vec<u8> {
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
pub(super) fn flat_box(w: usize, h: usize, back: Rgb, radius: f32) -> Vec<u8> {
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
pub(super) fn strength(up: f32, most: usize, older: [f32; 2]) -> f32 {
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

fn dim(p: &mut [u8], a: f32) {
    if a < 1.0 && p[3] > 0 {
        p.iter_mut().for_each(|v| *v = (*v as f32 * a) as u8);
    }
}

/// Draws the cloud in around a point: `part` 0 leaves it as it is, and at 1 it reaches no further than `radius`.
pub(super) fn shrink_cloud(px: &mut [u8], [w, h]: [usize; 2], [x, y]: [f32; 2], radius: f32, part: f32) {
    // Dense so far out, as a part of the radius.
    const DENSE: f32 = 0.4;
    let all = x.max(w as f32 - x).hypot(y.max(h as f32 - y)) / DENSE;
    let r = all * (radius / all).powf(part);
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let d = ((i % w) as f32 + 0.5 - x).hypot((i / w) as f32 + 0.5 - y) / r;
        if d > DENSE {
            dim(p, 1.0 - smooth((d - DENSE) / (1.0 - DENSE)));
        }
    }
}

/// The same for the box: at 1 it reaches `half` to each side of the point. `corner` is the radius of its corners.
pub(super) fn shrink_box(px: &mut [u8], [w, h]: [usize; 2], [x, y]: [f32; 2], corner: f32, [half, small]: [f32; 2], part: f32) {
    let to = |from: f32, to: f32| from + (to - from) * part;
    let (left, right) = (to(0.0, x - half), to(w as f32, x + half));
    let (top, bottom) = (to(0.0, y - half), to(h as f32, y + half));
    let radius = to(corner.min(h as f32 / 2.0), small);
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let (px, py) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let past = |at: f32, from: f32, to: f32| (from + radius - at).max(at - to + radius);
        let (dx, dy) = (past(px, left, right), past(py, top, bottom));
        // How far inside the rounded edge.
        let out = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0);
        dim(p, (radius + 0.5 - out).clamp(0.0, 1.0));
    }
}

/// Puts a part of a picture, `area` (left, top, right, bottom), over another of the same width, at `size` of its own
/// around a point, and `strong` from 0 to 1.
pub(super) fn draw_in(px: &mut [u8], picture: &[u8], w: usize, area: [f32; 4], [x, y]: [f32; 2], size: f32, strong: f32) {
    let h = px.len() / 4 / w;
    if size < 0.02 || strong <= 0.0 {
        return;
    }
    // Several points for each pixel, so that small letters don't flicker.
    let n = (1.0 / size).ceil().min(4.0) as usize;
    let from = |v: f32, about: f32, most: usize| ((about + (v - about) * size).floor().max(0.0) as usize).min(most);
    let to = |v: f32, about: f32, most: usize| ((about + (v - about) * size).ceil().max(0.0) as usize + 1).min(most);
    for yy in from(area[1], y, h)..to(area[3], y, h) {
        for xx in from(area[0], x, w)..to(area[2], x, w) {
            let mut sum = [0f32; 4];
            for k in 0..n * n {
                let at = |v: usize, k: usize, about: f32| about + (v as f32 + (k as f32 + 0.5) / n as f32 - about) / size - 0.5;
                let (sx, sy) = (at(xx, k % n, x), at(yy, k / n, y));
                let (left, top) = (sx.floor(), sy.floor());
                for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let (cx, cy) = (left + dx, top + dy);
                    if cx < 0.0 || cy < 0.0 || cx >= w as f32 || cy >= h as f32 {
                        continue;
                    }
                    let p = &picture[(cy as usize * w + cx as usize) * 4..][..4];
                    if p[3] > 0 {
                        let share = (1.0 - (sx - cx).abs()) * (1.0 - (sy - cy).abs());
                        sum.iter_mut().zip(p).for_each(|(s, v)| *s += *v as f32 * share);
                    }
                }
            }
            let part = strong / (n * n) as f32;
            let sum = sum.map(|v| v * part);
            if sum[3] > 0.0 {
                let left = 1.0 - (sum[3] / 255.0).min(1.0);
                let p = &mut px[(yy * w + xx) * 4..][..4];
                p.iter_mut().zip(sum).for_each(|(p, v)| *p = (*p as f32 * left + v + 0.5) as u8);
            }
        }
    }
}
