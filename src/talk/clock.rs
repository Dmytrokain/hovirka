//! One clock for two streams. The sound of the computer stops coming while nothing plays, so counting samples would
//! move it earlier and earlier against the microphone. And two devices never run equally fast.

use super::RATE;
use crate::audio;

/// Less than this between two pieces is only the system's unsteadiness, not silence.
const LATE: usize = RATE / 10;
/// Quieter than this, a piece can be left out without cutting a word.
const QUIET: f32 = 0.01;
/// This far ahead isn't left to the next pause.
const FAR: usize = RATE / 2;

/// The sound of one side, with silence where none came.
#[derive(Default)]
pub struct Track {
    sound: Vec<f32>,
    /// Samples since the start that were taken already.
    taken: usize,
    /// It ran ahead of the clock, and is on its way back.
    ahead: bool,
}

impl Track {
    /// `end`: when the last sample of `x` was heard, in samples since the start.
    pub fn add(&mut self, x: &[f32], end: usize) {
        let (start, have) = (end.saturating_sub(x.len()), self.end());
        if start > have + LATE {
            self.silence_to(start);
        }
        // What came in a burst after a break may already be in the past: then it just follows. But a side that stays
        // ahead, as with a fast device, goes back to the clock by leaving out quiet pieces.
        let over = (self.end() + x.len()).saturating_sub(end);
        self.ahead = over > 0 && (self.ahead || over > LATE);
        let skip = if self.ahead && (over > FAR || audio::rms(x) < QUIET) { over.min(x.len()) } else { 0 };
        self.sound.extend_from_slice(&x[skip..]);
    }

    /// How far this side is known.
    pub fn end(&self) -> usize {
        self.taken + self.sound.len()
    }

    /// Nothing came until now, and it's too late for it to be on its way.
    pub fn silence_to(&mut self, at: usize) {
        let n = at.saturating_sub(self.taken);
        if n > self.sound.len() {
            self.sound.resize(n, 0.0);
        }
    }

    fn take(&mut self, n: usize) -> Vec<f32> {
        self.taken += n;
        self.sound.drain(..n).collect()
    }

    /// The stretch known of both sides by `now`. A side that is quiet for `LATE` or longer doesn't hold up the other.
    pub fn both(a: &mut Track, b: &mut Track, now: usize) -> (Vec<f32>, Vec<f32>) {
        let sure = now.saturating_sub(2 * LATE);
        a.silence_to(sure);
        b.silence_to(sure);
        let n = a.end().min(b.end()).saturating_sub(a.taken);
        (a.take(n), b.take(n))
    }

    /// Everything of both sides, as far as `now` or the longer one, with silence where the other has nothing.
    pub fn rest(a: &mut Track, b: &mut Track, now: usize) -> (Vec<f32>, Vec<f32>) {
        let end = now.max(a.end()).max(b.end());
        a.silence_to(end);
        b.silence_to(end);
        (a.take(end - a.taken), b.take(end - b.taken))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_fills_what_never_came() {
        let (mut me, mut others) = (Track::default(), Track::default());
        let (mut mine, mut theirs) = (Vec::new(), Vec::new());
        // Ten seconds of 10 ms pieces; the others only play from 4 to 6 s.
        for i in 0..1000 {
            let end = (i + 1) * 160;
            me.add(&[0.5; 160], end);
            if (400..600).contains(&i) {
                others.add(&[0.9; 160], end);
            }
            let (a, b) = Track::both(&mut me, &mut others, end);
            assert_eq!(a.len(), b.len());
            mine.extend(a);
            theirs.extend(b);
        }
        assert!(mine.len() >= 10 * RATE - 2 * LATE && mine.iter().all(|&s| s == 0.5));
        let (from, to) = (theirs.iter().position(|&s| s > 0.0).unwrap(), theirs.iter().rposition(|&s| s > 0.0).unwrap());
        assert!(from.abs_diff(4 * RATE) <= 160 && to.abs_diff(6 * RATE) <= 160, "{from} {to}");
    }

    #[test]
    fn a_side_that_ran_ahead_waits_for_a_pause() {
        let mut t = Track::default();
        t.add(&[0.5; 160], 4000);
        // Words that came in a burst are all kept.
        for _ in 0..12 {
            t.add(&[0.5; 160], 4000);
        }
        assert_eq!(t.end(), 4000 + 12 * 160);
        for _ in 0..12 {
            t.add(&[0.0; 160], 4000);
        }
        assert_eq!(t.end(), 4000 + 12 * 160);
    }

    #[test]
    fn unsteady_pieces_stay_whole() {
        let mut t = Track::default();
        for (i, late) in [0, 700, 100, 900, 0].into_iter().enumerate() {
            t.add(&[1.0; 160], (i + 1) * 160 + late);
        }
        assert_eq!(t.sound, [1.0; 800]);
    }
}
