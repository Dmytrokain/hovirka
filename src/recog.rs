//! Speech recognition: decodes while you speak, so long dictations finish quickly.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, RecvError};

use tinyasr::{DEFAULT_BEAM, Event, Files, Models, Options, Session, Transcription, Word};

use crate::text::{ask, commands};
use crate::tr::{fill, tr};
use crate::{langs, models, settings, slang, words};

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
    /// The final text as recognized (see `text::finish`), and the code of its language.
    Text(String, String),
    Cancelled,
    Problem(String),
}

/// Finds where speech starts and ends. Every language needs it, and it's small, so it is part of the program.
pub static VAD: &[u8] = include_bytes!("../res/silero_vad.onnx");

/// How strongly the user's own words are preferred. In tests with 64 words, the library's 1.3 corrected nothing, and
/// from 3 on the words turned up where nobody had said them.
pub const HINT_STRENGTH: f32 = 2.0;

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

pub fn add(text: &mut String, words: Vec<Word>) {
    for w in words {
        if !w.join && !text.is_empty() {
            text.push(' ');
        }
        text.push_str(w.text.trim());
    }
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
    fn push(&mut self, pcm: &[f32]) -> Option<String> {
        let mut now = None;
        for e in self.session.push(pcm) {
            match e {
                Event::Commit(ws) => {
                    add(&mut self.fixed, ws);
                    now = Some(self.fixed.clone());
                }
                Event::Partial { open, tail } => {
                    let mut t = self.fixed.clone();
                    add(&mut t, open);
                    add(&mut t, tail);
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
    let mut text = String::new();
    let mut peak = 0f32;
    let mut own: Vec<String> = Vec::new();
    let mut reload = false;
    loop {
        if reload && cur.is_none() {
            return Ok(());
        }
        match rx.recv()? {
            Job::Reload => reload = true,
            Job::Begin(lang) => {
                text.clear();
                peak = 0.0;
                let s = settings::get();
                let names = if s.cloud { ask::own_names(&s, &lang) } else { Vec::new() };
                let cloud = s.cloud;
                own = slang::entries(&s, &lang);
                let added = slang::own_hints(&s, &lang);
                let mut hints = words::hints(&s.words);
                hints.extend(added.iter().map(String::as_str));
                if cloud {
                    // So that the app's name is heard when it's asked something. The user's words matter more, then the
                    // name they gave it.
                    hints.extend(names.iter().map(String::as_str));
                    hints.extend(ask::names(&lang));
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
                        // People start speaking at once; without a lead-in the first word can be lost.
                        t.push(&[0.0; 4800]);
                        preview = if s.live { Preview::new(m, &lang, &hints).ok() } else { None };
                        if let Some(p) = &mut preview {
                            p.push(&[0.0; 4800]);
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
                    while let Some(ws) = t.next() {
                        add(&mut text, ws);
                    }
                    if let Some(live) = preview.as_mut().and_then(|p| p.push(&pcm)) {
                        done(Outcome::Live(words::fix(&live, &own)));
                    }
                }
            }
            Job::End => {
                preview = None;
                if let Some(mut t) = cur.take() {
                    // A key let go right after a word leaves no silence, and the model writes nothing for a short phrase then.
                    t.push(&[0.0; 8000]);
                    t.finish();
                    for ws in t.by_ref() {
                        add(&mut text, ws);
                    }
                    done(if !text.is_empty() {
                        Outcome::Text(finish(&text), t.lang().to_string())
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
