//! Writing down a conversation: the microphone is "me", and the sound of the computer is "the others".
//!
//! Apart from dictation on purpose: both can go on at once, and nothing here is typed anywhere. The sound is never
//! kept. It is cut into phrases at pauses; each gets its own language, and then its text.

mod clock;
pub mod desk;
mod echo;
pub mod mix;
mod phrases;
pub mod record;
pub mod sound;
pub mod store;
pub mod sum;
pub mod tidy;
mod tongue;
pub mod wire;

use std::collections::VecDeque;

use tinyasr::{DEFAULT_BEAM, Transcription};

#[allow(unused_imports)] // until the streams are there
pub use clock::Track;
use echo::Echo;
use phrases::{Cutter, Phrase};
use tongue::Tongue;

use crate::recog::{self, Loaded};
use crate::{settings, slang, words};

/// Samples in a second: everything here is 16 kHz, one channel.
pub const RATE: usize = 16_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Me,
    Others,
}

/// What someone said in one go.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub who: Who,
    /// Seconds from the start of the conversation.
    pub from: f32,
    pub to: f32,
    pub lang: String,
    pub text: String,
}

/// A time in a conversation as people read it: "00:04", "1:02:05".
pub fn time(secs: f32) -> String {
    let s = secs.max(0.0) as u32;
    if s < 3600 { format!("{:02}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}

struct Side {
    who: Who,
    cutter: Cutter,
    /// The language of the phrase before, for those too short to tell.
    lang: Option<String>,
}

/// Turns the sound of both sides into lines.
pub struct Listener {
    models: Loaded,
    /// The languages to choose from.
    langs: Vec<String>,
    tongue: Tongue,
    echo: Option<Echo>,
    sides: [Side; 2],
    ready: VecDeque<(usize, Phrase)>,
}

impl Listener {
    /// `langs`: the codes to choose from, or the only one. `echo`: whether the microphone may hear the others.
    pub fn new(langs: &[String], echo: bool) -> Result<Listener, String> {
        let mut models = Loaded::default();
        models.choose(&langs.iter().map(String::as_str).collect::<Vec<_>>());
        // A language that isn't downloaded can't be written, so it isn't one to choose either.
        let known: Vec<String> = langs.iter().filter(|l| models.get(l).is_ok()).cloned().collect();
        if let Some(Err(e)) = langs.first().filter(|_| known.is_empty()).map(|l| models.get(l).map(drop)) {
            return Err(e);
        }
        let side = |who| Ok::<_, String>(Side { who, cutter: Cutter::new(recog::VAD)?, lang: None });
        Ok(Listener { models, langs: known, tongue: Tongue::new()?, echo: echo.then(Echo::new), sides: [side(Who::Me)?, side(Who::Others)?], ready: VecDeque::new() })
    }

    /// The next sound of both sides, the same stretch of time and so the same length: see `Track`.
    pub fn push(&mut self, me: &[f32], others: &[f32]) {
        let clean;
        let me = match &mut self.echo {
            Some(e) => {
                clean = e.remove(me, others);
                &clean[..]
            }
            None => me,
        };
        for (i, x) in [me, others].into_iter().enumerate() {
            self.ready.extend(self.sides[i].cutter.push(x).into_iter().map(|p| (i, p)));
        }
    }

    /// The conversation is over: what is still being said ends here.
    pub fn finish(&mut self) {
        if let Some(e) = &mut self.echo {
            let rest = e.finish();
            self.ready.extend(self.sides[0].cutter.push(&rest).into_iter().map(|p| (0, p)));
        }
        for (i, s) in self.sides.iter_mut().enumerate() {
            self.ready.extend(s.cutter.finish().map(|p| (i, p)));
        }
    }

    /// The text of the next finished phrase, if there is one. Takes a moment, so new sound must wait elsewhere.
    pub fn next_line(&mut self) -> Option<Result<Line, String>> {
        while let Some((i, p)) = self.ready.pop_front() {
            let side = &mut self.sides[i];
            let Some(lang) = self.tongue.choose(&p.sound, &self.langs, side.lang.as_deref()) else { continue };
            side.lang = Some(lang.clone());
            match write(&self.models, &lang, &p.sound) {
                Ok(text) if text.is_empty() => {}
                Ok(text) => {
                    let at = |samples: usize| samples as f32 / RATE as f32;
                    return Some(Ok(Line { who: side.who, from: at(p.from), to: at(p.from + p.sound.len()), lang, text }));
                }
                Err(e) => return Some(Err(e)),
            }
        }
        None
    }
}

fn write(models: &Loaded, lang: &str, sound: &[f32]) -> Result<String, String> {
    let s = settings::get();
    let m = models.get(lang)?;
    let mut t = Transcription::new(m, lang, DEFAULT_BEAM)?;
    let own = slang::own_hints(&s, lang);
    let hints: Vec<&str> = words::hints(&s.words).into_iter().chain(own.iter().map(String::as_str)).chain(slang::hints(&s, lang)).collect();
    t.set_context_phrases(&hints, recog::HINT_STRENGTH);
    // The same silence around it as around a dictation: without it, the first and the last word can be lost.
    t.push(&[0.0; 4800]);
    t.push(sound);
    t.push(&[0.0; 8000]);
    t.finish();
    let mut text = String::new();
    // What begins in the silence after the phrase, nobody said.
    recog::add(&mut text, recog::said(t.flatten().collect(), (4800 + sound.len()) as f32 / RATE as f32));
    if text.is_empty() {
        text = recog::again(m, lang, sound)?;
    }
    Ok(words::fix(&recog::finish(&text), &slang::entries(&s, lang)))
}
