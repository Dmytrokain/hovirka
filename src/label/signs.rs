//! What the wave turns into: a check mark when the text is typed, and a spark while a service rewrites. Each is a line
//! through the same number of points, so that one can glide into another. Around the middle, in units of 1/96 inch, with
//! y down.

/// How many points a line has.
#[allow(dead_code)]
pub const POINTS: usize = 61;

pub type Line = [[f32; 2]; POINTS];

#[allow(dead_code)]
pub fn check() -> Line {
    todo!()
}

/// A star with four tips, closed. It breathes and turns a little with `time`, in seconds.
#[allow(dead_code)]
pub fn spark(_time: f32) -> Line {
    todo!()
}

/// On the way from one line to another: 0 is `from`, 1 is `to`.
#[allow(dead_code)]
pub fn between(_from: &Line, _to: &Line, _part: f32) -> Line {
    todo!()
}
