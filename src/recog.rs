//! Speech recognition: decodes while you speak, so long dictations finish quickly.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;

use tinyasr::{DEFAULT_BEAM, Event, Models, Options, Session, Transcription, Word};

use crate::keys::LANGS;
use crate::settings;

pub enum Job {
    /// Start hearing this one of `LANGS`.
    Begin(usize),
    Audio(Vec<f32>),
    End,
    Abort,
    Error(String),
}

pub enum Outcome {
    /// The words so far, while still speaking; they may change.
    Live(String),
    Text(String),
    Cancelled,
    Problem(String),
}

pub fn load() -> Result<Models, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // Next to the .exe, or in the project folder when run from target\release.
    let dir: PathBuf = exe.ancestors().skip(1).take(3).map(|d| d.join("models")).find(|d| d.join("en-ru-uk.tzf").exists())
        .ok_or("The speech model is missing. Please install TinyASR Dictate again.")?;
    let mut m = Models::load_file(dir.join("en-ru-uk.tzf"), dir.join("silero_vad.onnx"))?;
    m.set_threads(4);
    Ok(m)
}

fn add(text: &mut String, words: Vec<Word>) {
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
    fn new(m: &'m Models, lang: &str) -> Result<Preview<'m>, String> {
        let t0 = std::time::Instant::now();
        // With a clock, the session limits its own work when the computer is busy.
        let opt = Options { clock: Some(Box::new(move || t0.elapsed().as_secs_f64())), ..Options::default() };
        Ok(Preview { session: Session::new(m, lang, opt)?, fixed: String::new(), shown: String::new() })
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

/// Handles jobs until the sender goes away.
pub fn run(m: &Models, rx: Receiver<Job>, mut done: impl FnMut(Outcome)) {
    let mut cur: Option<Transcription> = None;
    let mut preview: Option<Preview> = None;
    let mut text = String::new();
    let mut peak = 0f32;
    for job in rx {
        match job {
            Job::Begin(i) => {
                text.clear();
                peak = 0.0;
                match Transcription::new(m, LANGS[i].code, DEFAULT_BEAM) {
                    Ok(mut t) => {
                        // People start speaking at once; without a lead-in the first word can be lost.
                        t.push(&[0.0; 4800]);
                        preview = if settings::get().live { Preview::new(m, LANGS[i].code).ok() } else { None };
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
                        done(Outcome::Live(live));
                    }
                }
            }
            Job::End => {
                preview = None;
                if let Some(mut t) = cur.take() {
                    t.finish();
                    for ws in t {
                        add(&mut text, ws);
                    }
                    done(if !text.is_empty() {
                        Outcome::Text(std::mem::take(&mut text))
                    } else if peak == 0.0 {
                        Outcome::Problem("Microphone is silent: check mute and privacy settings".into())
                    } else {
                        Outcome::Problem("No speech heard".into())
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
