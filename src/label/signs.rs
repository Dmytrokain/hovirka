//! What the wave turns into: a check mark when the text is typed, and a spark while a service rewrites. Each is a line
//! through the same number of points, so that one can glide into another. Around the middle, in units of 1/96 inch, with
//! y down.

use std::f32::consts::{PI, TAU};

/// How many points a line has.
pub const POINTS: usize = 61;

pub type Line = [[f32; 2]; POINTS];

/// The point where the check mark turns, so that its corner stays sharp.
const TURN: usize = 22;

pub fn check() -> Line {
    let [start, turn, end] = [[-10.0, 0.0], [-3.0, 7.0], [11.0, -8.0]];
    std::array::from_fn(|i| {
        let (a, b, t) = if i <= TURN { (start, turn, i as f32 / TURN as f32) } else { (turn, end, (i - TURN) as f32 / (POINTS - 1 - TURN) as f32) };
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    })
}

/// A star with four tips, closed. It breathes and turns a little with `time`, in seconds. It starts at the left tip and
/// goes along the bottom first, as the check mark does, so that the one opens into the other without a tangle.
pub fn spark(time: f32) -> Line {
    // As large as fits below the words.
    let r = 11.5 * (1.0 + 0.1 * (time / 0.19).sin());
    let (sin, cos) = (0.35 * (time / 0.42).sin()).sin_cos();
    std::array::from_fn(|i| {
        let a = PI - i as f32 / (POINTS - 1) as f32 * TAU;
        let (x, y) = (r * a.cos().powi(3), r * a.sin().powi(3));
        [x * cos - y * sin, x * sin + y * cos]
    })
}

/// On the way from one line to another: 0 is `from`, 1 is `to`.
pub fn between(from: &Line, to: &Line, part: f32) -> Line {
    std::array::from_fn(|i| std::array::from_fn(|c| from[i][c] + (to[i][c] - from[i][c]) * part))
}
