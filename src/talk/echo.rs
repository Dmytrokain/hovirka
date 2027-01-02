//! Without headphones, the microphone hears the others from the speakers, and they would be written twice. WebRTC's
//! echo canceller, in Rust, takes them out: it knows what was played.

use sonora_aec3::block::Block;
use sonora_aec3::block_processor::BlockProcessor;
use sonora_aec3::config::EchoCanceller3Config;

use super::RATE;

/// Samples it works on at a time.
const BLOCK: usize = 64;
/// It expects samples the size of 16-bit ones.
const LOUD: f32 = 32768.0;
/// It can only take out what it was told of before the microphone hears it. On a Mac the sound of the computer comes at
/// the same time as its echo or even later, so the microphone waits this long for it.
const LEAD: usize = RATE / 10;

pub struct Echo {
    canceller: BlockProcessor,
    me: Vec<f32>,
    others: Vec<f32>,
    /// How much of the others is still to be left out, so that they are `LEAD` ahead.
    skip: usize,
}

impl Echo {
    pub fn new() -> Echo {
        Echo { canceller: BlockProcessor::new(&EchoCanceller3Config::default(), RATE, 1, 1), me: Vec::new(), others: Vec::new(), skip: LEAD }
    }

    /// The microphone without what the others said. The last `LEAD` of it, and up to a block, come only later.
    pub fn remove(&mut self, me: &[f32], others: &[f32]) -> Vec<f32> {
        self.me.extend_from_slice(me);
        let skip = self.skip.min(others.len());
        self.skip -= skip;
        self.others.extend_from_slice(&others[skip..]);
        self.clean()
    }

    /// Works on the whole blocks that are known of both.
    fn clean(&mut self) -> Vec<f32> {
        let whole = self.me.len().min(self.others.len()) / BLOCK * BLOCK;
        let mut clean = Vec::with_capacity(whole);
        for (m, o) in self.me[..whole].chunks_exact(BLOCK).zip(self.others[..whole].chunks_exact(BLOCK)) {
            let (mut mic, mut played) = (Block::new(1, 1), Block::new(1, 1));
            mic.view_mut(0, 0).iter_mut().zip(m).for_each(|(to, s)| *to = s * LOUD);
            played.view_mut(0, 0).iter_mut().zip(o).for_each(|(to, s)| *to = s * LOUD);
            self.canceller.buffer_render(&played);
            let clipped = m.iter().any(|s| s.abs() >= 0.99);
            self.canceller.process_capture(false, clipped, None, &mut mic);
            clean.extend(mic.view(0, 0).iter().map(|s| s / LOUD));
        }
        self.me.drain(..whole);
        self.others.drain(..whole);
        clean
    }

    /// What is left of the microphone; the last part of a block as it is. More may come after a pause.
    pub fn finish(&mut self) -> Vec<f32> {
        self.others.resize(self.me.len(), 0.0);
        let mut rest = self.clean();
        rest.append(&mut self.me);
        self.others.clear();
        self.skip = LEAD;
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise that comes and goes like syllables.
    fn voice(n: usize, mut seed: u32) -> Vec<f32> {
        let mut soft = 0.0;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            seed as f32 / u32::MAX as f32 - 0.5
        };
        (0..n)
            .map(|i| {
                soft += 0.3 * (next() - soft);
                soft * 0.6 * (i as f32 / 2500.0).sin().max(0.0)
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// The others from the speaker, quieter, and `late` samples later than the computer's sound; earlier if negative.
    fn leave(late: isize) {
        let others = voice(RATE * 12, 1);
        let heard: Vec<f32> = (0..others.len()).map(|i| i.checked_add_signed(-late).and_then(|i| others.get(i)).map_or(0.0, |s| s * 0.3)).collect();
        let mut e = Echo::new();
        let mut clean = Vec::new();
        for (m, o) in heard.chunks(357).zip(others.chunks(357)) {
            clean.extend(e.remove(m, o));
        }
        clean.extend(e.finish());
        assert_eq!(clean.len(), heard.len());
        let end = RATE * 6..;
        assert!(rms(&clean[end.clone()]) < rms(&heard[end.clone()]) / 10.0, "{late}: {} of {}", rms(&clean[end.clone()]), rms(&heard[end]));
    }

    #[test]
    fn the_others_leave_the_microphone() {
        leave(1900);
    }

    /// As on a Mac.
    #[test]
    fn the_others_leave_also_when_the_computers_sound_comes_late() {
        [0, -300, -800].into_iter().for_each(leave);
    }

    #[test]
    fn nothing_is_lost_at_a_pause() {
        let me = voice(RATE * 3 + 11, 7);
        let mut e = Echo::new();
        for _ in 0..2 {
            let mut clean = e.remove(&me, &vec![0.0; me.len()]);
            clean.extend(e.finish());
            assert_eq!(clean.len(), me.len());
        }
    }

    #[test]
    fn my_voice_stays_when_the_others_are_quiet() {
        let me = voice(RATE * 6, 7);
        let mut e = Echo::new();
        let mut clean = e.remove(&me, &vec![0.0; me.len()]);
        clean.extend(e.finish());
        assert!(rms(&clean) > rms(&me) * 0.7, "{} of {}", rms(&clean), rms(&me));
    }
}
