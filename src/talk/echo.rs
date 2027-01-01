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

pub struct Echo {
    canceller: BlockProcessor,
    me: Vec<f32>,
    others: Vec<f32>,
}

impl Echo {
    pub fn new() -> Echo {
        Echo { canceller: BlockProcessor::new(&EchoCanceller3Config::default(), RATE, 1, 1), me: Vec::new(), others: Vec::new() }
    }

    /// The microphone without what the others said. Up to a block of it comes only with the next call.
    pub fn remove(&mut self, me: &[f32], others: &[f32]) -> Vec<f32> {
        self.me.extend_from_slice(me);
        self.others.extend_from_slice(others);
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

    /// The last part of a block, as it is.
    pub fn finish(&mut self) -> Vec<f32> {
        self.others.clear();
        std::mem::take(&mut self.me)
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

    #[test]
    fn the_others_leave_the_microphone() {
        let others = voice(RATE * 12, 1);
        // From the speaker to the microphone: later, and quieter.
        let heard: Vec<f32> = (0..others.len()).map(|i| if i < 1900 { 0.0 } else { others[i - 1900] * 0.3 }).collect();
        let mut e = Echo::new();
        let mut clean = Vec::new();
        for (m, o) in heard.chunks(357).zip(others.chunks(357)) {
            clean.extend(e.remove(m, o));
        }
        clean.extend(e.finish());
        assert_eq!(clean.len(), heard.len());
        let end = RATE * 6..;
        assert!(rms(&clean[end.clone()]) < rms(&heard[end.clone()]) / 10.0, "{} of {}", rms(&clean[end.clone()]), rms(&heard[end]));
    }

    #[test]
    fn my_voice_stays_when_the_others_are_quiet() {
        let me = voice(RATE * 6, 7);
        let clean = Echo::new().remove(&me, &vec![0.0; me.len()]);
        assert!(rms(&clean) > rms(&me) * 0.7, "{} of {}", rms(&clean), rms(&me));
    }
}
