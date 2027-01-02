//! Cuts the sound of one side into phrases at the pauses. People change languages between phrases, seldom within one,
//! and a phrase is enough to tell which it is.

use tinyasr::{Vad, VadState};

use super::RATE;

/// Samples the model for speech looks at together.
const CHUNK: usize = 512;
/// Speech begins above the first and ends below the second.
const ON: f32 = 0.5;
const OFF: f32 = 0.35;
/// This long without speech ends a phrase. In tests with two languages, shorter ones cut off single words, whose
/// language can't be told.
const PAUSE: usize = RATE * 55 / 100;
/// Shorter than this is a click or a cough.
const SHORTEST: usize = RATE / 4;
/// Kept around a phrase, as words begin and end softly.
const AROUND: usize = RATE / 5;
/// Someone who doesn't pause still sees their words; the library takes at most 30 s for the language, too.
const LONGEST: usize = RATE * 20;
/// Where a phrase that long may be cut: at the least speech in its end.
const CUT_IN: usize = RATE * 5;

pub struct Phrase {
    /// Samples since the start of the conversation.
    pub from: usize,
    pub sound: Vec<f32>,
}

pub struct Cutter {
    vad: Vad,
    state: VadState,
    /// What is still needed, from the sample `at` on.
    kept: Vec<f32>,
    at: usize,
    /// How sure it was of speech in each chunk of `kept` that was looked at.
    speech: Vec<f32>,
    /// The chunk in `speech` where the phrase begins, and the last one with speech.
    open: Option<(usize, usize)>,
}

impl Cutter {
    pub fn new(vad: &[u8]) -> Result<Cutter, String> {
        Ok(Cutter { vad: Vad::from_onnx(vad)?, state: VadState::new(), kept: Vec::new(), at: 0, speech: Vec::new(), open: None })
    }

    pub fn push(&mut self, x: &[f32]) -> Vec<Phrase> {
        self.kept.extend_from_slice(x);
        let mut done = Vec::new();
        while self.kept.len() >= (self.speech.len() + 1) * CHUNK {
            let from = self.speech.len() * CHUNK;
            let p = self.vad.chunk(&mut self.state, &self.kept[from..from + CHUNK]);
            done.extend(self.heard(p));
        }
        done
    }

    pub fn finish(&mut self) -> Option<Phrase> {
        let (from, last) = self.open.take()?;
        self.cut(from, last + 1)
    }

    /// The next chunk has speech with the probability `p`.
    fn heard(&mut self, p: f32) -> Option<Phrase> {
        let now = self.speech.len();
        self.speech.push(p);
        match &mut self.open {
            None if p > ON => self.open = Some((now, now)),
            None => self.forget((now + 1).saturating_sub(AROUND / CHUNK + 1)),
            Some((_, last)) if p > OFF => *last = now,
            Some(_) => {}
        }
        let (from, last) = self.open?;
        if (now - last) * CHUNK >= PAUSE {
            self.open = None;
            return self.cut(from, last + 1);
        }
        if (now + 1 - from) * CHUNK >= LONGEST {
            let least = (now + 1 - CUT_IN / CHUNK..=now).min_by(|&a, &b| self.speech[a].total_cmp(&self.speech[b])).unwrap_or(now);
            let phrase = self.cut(from, least);
            // The rest goes on as the next phrase. `cut` left no more than `AROUND` before it.
            let begins = self.speech.len() - (now + 1 - least);
            self.open = Some((begins, self.speech.len() - 1));
            return phrase;
        }
        None
    }

    /// Takes the chunks `from..to` as a phrase, unless it's too short for one.
    fn cut(&mut self, from: usize, to: usize) -> Option<Phrase> {
        let (a, b) = ((from * CHUNK).saturating_sub(AROUND), (to * CHUNK + AROUND).min(self.kept.len()));
        let phrase = ((to - from) * CHUNK >= SHORTEST).then(|| Phrase { from: self.at + a, sound: self.kept[a..b].to_vec() });
        self.forget(to);
        phrase
    }

    fn forget(&mut self, chunks: usize) {
        self.speech.drain(..chunks);
        self.kept.drain(..chunks * CHUNK);
        self.at += chunks * CHUNK;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Feeds chunks that are speech (true) or not, and returns where each phrase lies, in seconds.
    fn phrases(parts: &[(bool, f32)]) -> Vec<(f32, f32)> {
        let mut c = Cutter::new(crate::recog::VAD).unwrap();
        let mut found = Vec::new();
        for &(speech, secs) in parts {
            for _ in 0..(secs * RATE as f32) as usize / CHUNK {
                c.kept.extend([0.0; CHUNK]);
                found.extend(c.heard(if speech { 0.9 } else { 0.0 }));
            }
        }
        found.extend(c.finish());
        assert!(c.kept.len() < 2 * RATE);
        found.iter().map(|p| (p.from as f32 / RATE as f32, (p.from + p.sound.len()) as f32 / RATE as f32)).collect()
    }

    fn close(a: &[(f32, f32)], b: &[(f32, f32)]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() < 0.3 && (a.1 - b.1).abs() < 0.3), "{a:?}, not {b:?}");
    }

    #[test]
    fn a_pause_ends_a_phrase() {
        close(&phrases(&[(false, 60.0), (true, 2.0), (false, 1.0), (true, 3.0), (false, 0.3), (true, 1.0), (false, 5.0)]), &[(59.8, 62.2), (62.8, 67.5)]);
    }

    #[test]
    fn a_click_is_no_phrase_and_the_last_words_count() {
        close(&phrases(&[(false, 1.0), (true, 0.1), (false, 2.0), (true, 1.0)]), &[(2.9, 4.1)]);
    }

    #[test]
    fn someone_who_never_pauses_is_cut_where_they_breathe() {
        let found = phrases(&[(true, 17.0), (false, 0.2), (true, 15.0)]);
        close(&found, &[(0.0, 17.3), (16.8, 32.2)]);
    }

    #[test]
    fn silence_is_quiet() {
        let mut c = Cutter::new(crate::recog::VAD).unwrap();
        assert!(c.push(&vec![0.0; RATE * 5]).is_empty() && c.finish().is_none());
        assert!(c.kept.len() < RATE);
    }
}
