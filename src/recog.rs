//! Speech recognition: decodes while you speak, so long dictations finish quickly.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvError};

use tinyasr::{DEFAULT_BEAM, Event, Files, Models, Options, Session, Transcription, Vad, VadState, Word};

use crate::text::{ask, commands};
use crate::tr::{fill, tr};
use crate::{audio, langs, models, settings, slang, words};

pub enum Job {
    /// Start hearing the language with this code.
    Begin(String),
    Audio(Vec<f32>),
    End,
    Abort,
    Error(String),
    /// The chosen languages or the downloaded models changed.
    Reload,
}

pub enum Outcome {
    /// The words so far, while still speaking; they may change.
    Live(String),
    /// The final text as recognized (see `text::finish_seen`), the code of its language, and the last live text.
    Text(String, String, String),
    Cancelled,
    Problem(String),
}

/// Finds where speech starts and ends. Every language needs it, and it's small, so it is part of the program.
pub static VAD: &[u8] = include_bytes!("../res/silero_vad.onnx");

/// How strongly the user's own words are preferred. In tests with 64 words, the library's 1.3 corrected nothing, and
/// from 3 on the words turned up where nobody had said them.
pub const HINT_STRENGTH: f32 = 2.0;
/// People start speaking at once; without a lead-in the first word can be lost.
pub const LEAD: usize = 4800;

/// The models of the chosen languages, all kept in memory so that no hotkey has to wait for one.
#[derive(Default)]
pub struct Loaded {
    by_name: HashMap<&'static str, Models>,
    by_lang: HashMap<String, Result<&'static str, String>>,
    /// When each loaded model's file was last changed: a newer file means a newer model, to be loaded again.
    stamps: HashMap<&'static str, Option<std::time::SystemTime>>,
}

impl Loaded {
    fn update(&mut self) {
        let binds = settings::get().binds;
        self.choose(&binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>());
    }

    /// Loads the models for these languages, and forgets the others.
    pub fn choose(&mut self, codes: &[&str]) {
        let wanted = langs::models_for(codes);
        let stamps = &self.stamps;
        self.by_name.retain(|n, _| wanted.iter().flatten().any(|m| m.name == *n && stamps.get(n).copied().flatten() == models::changed(m)));
        self.by_lang.clear();
        for (code, model) in codes.iter().zip(wanted) {
            let r = model.ok_or_else(|| tr("Unknown language").to_string()).and_then(|m| self.load(m).map(|_| m.name));
            self.by_lang.insert(code.to_string(), r);
        }
    }

    fn load(&mut self, m: &'static langs::Model) -> Result<(), String> {
        if !self.by_name.contains_key(m.name) {
            let path = models::find(m).ok_or_else(|| tr("This language isn't downloaded yet: open the settings").to_string())?;
            self.stamps.insert(m.name, models::changed(m));
            let asr = std::fs::read(path).map_err(|e| fill("Can't read the speech model: {error}", &[("error", &e.to_string())]))?;
            let mut loaded = Models::load(Files { asr: &asr, vad: VAD })?;
            loaded.set_threads(std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4));
            self.by_name.insert(m.name, loaded);
        }
        Ok(())
    }

    pub fn get(&self, lang: &str) -> Result<&Models, String> {
        let name = self.by_lang.get(lang).ok_or_else(|| tr("Unknown language").to_string())?.clone()?;
        Ok(&self.by_name[name])
    }
}

/// Longer recordings aren't tried again: see `again`.
pub const SHORT: usize = 16_000 * 5;
/// Silence after each time in `again`.
const BETWEEN: usize = 3200;

/// The text of a short recording in which speech was heard, but no words. The model often writes nothing for a single
/// short word, such as "так" or "ой", though it hears it well. Said three times in a row, it has enough to go by. In
/// tests with 210 recordings of such words by five voices, 113 were lost at first, and 28 after this.
/// Only what is heard at least twice counts: the last time may end in words that nobody said, and so may mere noise.
pub fn again(m: &Models, lang: &str, sound: &[f32]) -> Result<String, String> {
    if sound.len() > SHORT {
        return Ok(String::new());
    }
    // Without the beam, which finds "nothing was said" likelier here.
    let mut t = Transcription::new(m, lang, 1)?;
    t.push(&[0.0; LEAD]);
    for _ in 0..3 {
        t.push(sound);
        t.push(&[0.0; BETWEEN]);
    }
    t.push(&[0.0; 8000]);
    t.finish();
    let each = (sound.len() + BETWEEN) as f32;
    let mut times = [const { String::new() }; 3];
    for w in t.flatten() {
        let n = (((w.start + w.end) / 2.0 * 16_000.0 - LEAD as f32) / each).clamp(0.0, 2.0) as usize;
        add(&mut times[n], vec![w]);
    }
    Ok(twice(&times))
}

/// The first text if another one says the same, or else the second if the third does.
fn twice(times: &[String; 3]) -> String {
    let letters = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    // The same word may be heard a bit longer the next time: "ой-ой", "ой-ой-ой".
    let same = |a: &str, b: &str| {
        let (a, b) = (letters(a), letters(b));
        !a.is_empty() && !b.is_empty() && (a.starts_with(&b) || b.starts_with(&a))
    };
    let [a, b, c] = times;
    let text = if same(a, b) || same(a, c) { a } else if same(b, c) { b } else { return String::new() };
    // The mark after it is for what came next, the same word again.
    let Some(text) = text.strip_suffix("...").or(text.strip_suffix([',', '…'])) else { return text.clone() };
    let mut first = text.chars();
    first.next().map(|f| f.to_uppercase().collect::<String>() + first.as_str() + ".").unwrap_or_default()
}

pub fn add(text: &mut String, words: Vec<Word>) {
    for w in words {
        if !w.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(w.text.trim());
    }
}

/// Notes until when anyone spoke. After that the model may go on by itself, as books do: "Ой-ой-ой, — сказав він".
struct Ear {
    vad: Vad,
    state: VadState,
    rest: Vec<f32>,
    /// Samples looked at, and where speech was last heard among them.
    at: usize,
    spoke: usize,
}

impl Ear {
    fn new() -> Result<Ear, String> {
        Ok(Ear { vad: Vad::from_onnx(VAD)?, state: VadState::new(), rest: Vec::new(), at: 0, spoke: 0 })
    }

    fn begin(&mut self) {
        (self.state, self.at, self.spoke) = (VadState::new(), 0, 0);
        self.rest.clear();
    }

    fn push(&mut self, x: &[f32]) {
        self.rest.extend_from_slice(x);
        let whole = self.rest.len() / 512 * 512;
        for chunk in self.rest[..whole].chunks_exact(512) {
            self.at += 512;
            if self.vad.chunk(&mut self.state, chunk) > 0.35 {
                self.spoke = self.at;
            }
        }
        self.rest.drain(..whole);
    }

    /// The time in seconds after which a word can't have been said: speech can end softly, and a word be noticed late.
    fn end(&self) -> f32 {
        self.spoke as f32 / 16_000.0 + 0.2
    }
}

/// Without the last words if they begin after `end`, unless there are no others.
pub fn said(mut words: Vec<Word>, end: f32) -> Vec<Word> {
    let keep = words.iter().rposition(|w| w.start <= end).map_or(0, |i| i + 1);
    if keep > 0 && keep < words.len() {
        words.truncate(keep);
        trim(&mut words);
    }
    words
}

/// What is left ends as a sentence does, not with a dash or a comma.
fn trim(words: &mut Vec<Word>) {
    while let Some(w) = words.last_mut() {
        let text = w.text.trim_end_matches(['—', '–', '-', ',', ' ']);
        if text.is_empty() && !w.text.is_empty() {
            words.pop();
            continue;
        }
        if text.len() < w.text.len() {
            w.text = format!("{text}.");
        }
        return;
    }
}

/// Without the last words that are only a guess at how the sentence will end. Made up, they come all at once, 0.04 s
/// each, or follow a dash, as in "— сказав він". If they are said after all, they are shown a moment later.
fn sure(mut words: Vec<Word>) -> Vec<Word> {
    let mut keep = words.len();
    while keep > 1 && words[keep - 1].start - words[keep - 2].start < 0.09 && !words[keep - 1].join {
        keep -= 1;
    }
    let letters = |w: &Word| w.text.chars().any(char::is_alphanumeric);
    if let Some(dash) = words[..keep].iter().rposition(|w| !letters(w) && w.text.contains(['—', '–']))
        && keep - dash <= 3
    {
        keep = dash;
    }
    if keep < words.len() {
        words.truncate(keep);
        // The sentence goes on, so nothing is put after it.
        while words.last().is_some_and(|w| !letters(w)) {
            words.pop();
        }
    }
    words
}

/// The live text. Only for show: what gets typed comes from the more accurate full pass.
struct Preview<'m> {
    session: Session<'m>,
    fixed: String,
    shown: String,
}

impl<'m> Preview<'m> {
    fn new(m: &'m Models, lang: &str, hints: &[&str]) -> Result<Preview<'m>, String> {
        let t0 = std::time::Instant::now();
        // With a clock, the session limits its own work when the computer is busy.
        let opt = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), ..Options::default() };
        let mut session = Session::new(m, lang, opt)?;
        session.set_context_phrases(hints, HINT_STRENGTH);
        Ok(Preview { session, fixed: String::new(), shown: String::new() })
    }

    /// The new text, if it changed.
    /// `end`: after which no word can have been said.
    fn push(&mut self, pcm: &[f32], end: f32) -> Option<String> {
        let mut now = None;
        for e in self.session.push(pcm) {
            match e {
                Event::Commit(ws) => {
                    add(&mut self.fixed, said(ws, end));
                    now = Some(self.fixed.clone());
                }
                Event::Partial { open, tail } => {
                    let mut t = self.fixed.clone();
                    let words = open.into_iter().chain(tail).collect();
                    add(&mut t, sure(said(words, end)));
                    now = Some(t);
                }
                _ => {}
            }
        }
        now.filter(|t| *t != self.shown).inspect(|t| self.shown.clone_from(t))
    }
}

/// Japanese and Chinese sentences sometimes get a second, Latin full stop from the library.
pub fn finish(text: &str) -> String {
    text.strip_suffix('.').filter(|t| t.ends_with(['。', '！', '？'])).unwrap_or(text).to_string()
}

/// Handles jobs until the sender goes away.
pub fn run(rx: Receiver<Job>, mut done: impl FnMut(Outcome)) {
    let mut models = Loaded::default();
    loop {
        models.update();
        if serve(&models, &rx, &mut done).is_err() {
            return;
        }
    }
}

/// Handles jobs until the models have to change.
fn serve(models: &Loaded, rx: &Receiver<Job>, done: &mut impl FnMut(Outcome)) -> Result<(), RecvError> {
    let mut cur: Option<Transcription> = None;
    let mut preview: Option<Preview> = None;
    let mut heard: Vec<Word> = Vec::new();
    let mut ear = Ear::new().ok();
    let mut peak = 0f32;
    // The sound, while it's short enough to be tried again.
    let mut sound: Vec<f32> = Vec::new();
    let mut code = String::new();
    let mut own: Vec<String> = Vec::new();
    // What the user calls the app, and whether it can be asked anything.
    let mut names: Vec<String> = Vec::new();
    let mut cloud = false;
    let mut reload = false;
    loop {
        if reload && cur.is_none() {
            return Ok(());
        }
        match rx.recv()? {
            Job::Reload => reload = true,
            Job::Begin(lang) => {
                heard.clear();
                peak = 0.0;
                sound.clear();
                code.clone_from(&lang);
                let s = settings::get();
                names = if s.cloud { ask::own_names(&s, &lang) } else { Vec::new() };
                let likely = if s.cloud { ask::likely(&lang, &names) } else { Vec::new() };
                audio::expect_more(false);
                cloud = s.cloud;
                own = slang::entries(&s, &lang);
                let added = slang::own_hints(&s, &lang);
                let mut hints = words::hints(&s.words);
                hints.extend(added.iter().map(String::as_str));
                if cloud {
                    // So that the app's name is heard when it's asked something. The user's words matter more, then the
                    // name they gave it.
                    hints.extend(names.iter().map(String::as_str));
                    hints.extend(ask::names(&lang));
                    hints.extend(likely.iter().map(String::as_str));
                    hints.extend(s.styles.iter().filter_map(|e| Some(e.split_once('=')?.0.trim())).filter(|n| !n.is_empty()));
                }
                if s.commands {
                    // Said alone, a single word is easily misheard.
                    hints.extend(commands::undo_words(&lang));
                }
                // Last, as there are many, and the model takes about 60.
                hints.extend(slang::hints(&s, &lang));
                match models.get(&lang).and_then(|m| Ok((m, Transcription::new(m, &lang, DEFAULT_BEAM)?))) {
                    Ok((m, mut t)) => {
                        t.set_context_phrases(&hints, HINT_STRENGTH);
                        t.push(&[0.0; LEAD]);
                        preview = if s.live { Preview::new(m, &lang, &hints).ok() } else { None };
                        if let Some(p) = &mut preview {
                            p.push(&[0.0; LEAD], 0.0);
                        }
                        if let Some(e) = &mut ear {
                            e.begin();
                            e.push(&[0.0; LEAD]);
                        }
                        cur = Some(t);
                    }
                    Err(e) => done(Outcome::Problem(e)),
                }
            }
            Job::Audio(pcm) => {
                if let Some(t) = &mut cur {
                    peak = pcm.iter().fold(peak, |p, s| p.max(s.abs()));
                    t.push(&pcm);
                    if sound.len() <= SHORT {
                        sound.extend_from_slice(&pcm);
                    }
                    while let Some(ws) = t.next() {
                        heard.extend(ws);
                    }
                    if let Some(e) = &mut ear {
                        e.push(&pcm);
                    }
                    let end = ear.as_ref().map_or(f32::MAX, Ear::end);
                    if let Some(live) = preview.as_mut().and_then(|p| p.push(&pcm, end)) {
                        if cloud {
                            audio::expect_more(ask::called(&live, &code, &names));
                        }
                        done(Outcome::Live(words::fix(&live, &own)));
                    }
                }
            }
            Job::End => {
                let live = preview.take().map(|p| words::fix(&p.shown, &own)).unwrap_or_default();
                if let Some(mut t) = cur.take() {
                    // A key let go right after a word leaves no silence, and the model writes nothing for a short phrase then.
                    t.push(&[0.0; 8000]);
                    t.finish();
                    for ws in t.by_ref() {
                        heard.extend(ws);
                    }
                    let mut text = String::new();
                    add(&mut text, said(std::mem::take(&mut heard), ear.as_ref().map_or(f32::MAX, Ear::end)));
                    if text.is_empty() {
                        text = models.get(&code).and_then(|m| again(m, &code, &sound)).unwrap_or_default();
                    }
                    sound.clear();
                    done(if !text.is_empty() {
                        Outcome::Text(finish(&text), t.lang().to_string(), live)
                    } else if peak == 0.0 {
                        Outcome::Problem(tr("Microphone is silent: check mute and privacy settings").into())
                    } else {
                        Outcome::Problem(tr("No speech heard").into())
                    });
                }
            }
            Job::Abort => {
                cur = None;
                preview = None;
                done(Outcome::Cancelled);
            }
            Job::Error(e) => done(Outcome::Problem(e)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, start: f32) -> Word {
        Word { text: text.into(), start, end: start + 0.04, join: false }
    }

    fn text(words: Vec<Word>) -> String {
        let mut t = String::new();
        add(&mut t, words);
        t
    }

    /// The times are from recordings.
    #[test]
    fn words_that_nobody_said_go() {
        let he_said = vec![word("Так,", 0.48), word("—", 0.8), word("сказав", 1.0), word("він...", 1.04)];
        assert_eq!(text(said(he_said.clone(), 0.9)), "Так.");
        assert_eq!(text(said(he_said.clone(), 1.1)), "Так, — сказав він...");
        // Better too much than nothing.
        assert_eq!(text(said(he_said, 0.1)), "Так, — сказав він...");
        for (words, shown) in [
            (vec![word("Ну", 0.56), word("так.", 0.6)], "Ну"),
            (vec![word("Ой-ой-ой,", 0.3), word("—", 1.1), word("сказав", 1.3), word("він.", 1.6)], "Ой-ой-ой,"),
            (vec![word("Привіт,", 0.36), word("як", 1.44), word("справи?", 1.6)], "Привіт, як справи?"),
            (vec![word("—", 0.3), word("Ні.", 0.5)], ""),
            (vec![], ""),
        ] {
            assert_eq!(text(sure(words)), shown);
        }
    }

    #[test]
    fn only_what_is_heard_twice_counts() {
        for (times, text) in [
            (["Так,", "так,", "так..."], "Так."),
            (["Ого!", "Ого!", "Ого!"], "Ого!"),
            (["Ой-ой,", "ой-ой-ой!", "Ой-ой-ой!"], "Ой-ой."),
            (["Ой,", "ой,", "ой, я не знаю..."], "Ой."),
            (["", "ні,", "ні."], "Ні."),
            (["Р...", "", ""], ""),
            (["", "Раз...", ""], ""),
            (["А", "що?", "не так?"], ""),
            (["...", ",", "."], ""),
            (["", "", ""], ""),
        ] {
            assert_eq!(twice(&times.map(String::from)), text, "{times:?}");
        }
    }
}
