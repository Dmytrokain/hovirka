//! Learning how the name the user gave the app is recognized: they say it once in each language.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use crate::audio::{self, Cmd};
use crate::recog::{self, Outcome};
use crate::tr::tr;

/// How long the user has to say it.
const LISTEN: Duration = Duration::from_secs(3);
/// With loading the models and recognizing, so that the window never waits for good.
const AT_MOST: Duration = Duration::from_secs(15);

/// Listens for a moment and returns the name as recognized in this language, or what went wrong. Takes seconds.
pub fn once(lang: &str) -> Result<String, String> {
    // Threads of our own, as in `controller::start`: it doesn't run in the settings' process, and on macOS it goes on
    // dictating meanwhile. All that is shared with it are the level and the silence in `audio`, which are only numbers.
    let (audio_tx, audio_rx) = channel();
    let (job_tx, job_rx) = channel();
    let (out_tx, out_rx) = channel();
    std::thread::spawn(move || recog::run(job_rx, |o| _ = out_tx.send(o)));
    std::thread::spawn(move || audio::run(audio_rx, job_tx));
    _ = audio_tx.send(Cmd::Start(lang.into(), Instant::now()));
    // Returning drops `audio_tx`: that closes the microphone and ends both threads, also after an error.
    heard(&audio_tx, &out_rx, LISTEN, AT_MOST)
}

/// Stops listening after `listen`, and waits for the name. A problem ends it at once.
fn heard(audio: &Sender<Cmd>, outcomes: &Receiver<Outcome>, listen: Duration, at_most: Duration) -> Result<String, String> {
    let start = Instant::now();
    let mut listening = true;
    loop {
        let until = if listening { listen } else { at_most };
        match outcomes.recv_timeout(until.saturating_sub(start.elapsed())) {
            Ok(Outcome::Text(text, ..)) => return name(&text).ok_or_else(|| tr("That didn't sound like a name. Say just the name").into()),
            Ok(Outcome::Problem(e)) => return Err(e),
            // A microphone that didn't open is cancelled first, and then says why.
            Ok(Outcome::Live(_) | Outcome::Cancelled) => {}
            Err(_) if listening => {
                listening = false;
                _ = audio.send(Cmd::Stop(Instant::now()));
            }
            Err(_) => return Err(tr("Recognizing took too long. Please try again").into()),
        }
    }
}

/// Part of a word: a letter or a digit, or a mark that belongs to one, as in Hindi or Thai.
fn in_word(c: char) -> bool {
    c.is_alphanumeric()
        || matches!(c, '\u{300}'..='\u{36f}' | '\u{591}'..='\u{5c7}' | '\u{64b}'..='\u{65f}' | '\u{900}'..='\u{963}' | '\u{966}'..='\u{dff}' | '\u{e00}'..='\u{e4e}')
        || matches!(c, '\'' | '’' | 'ʼ' | '-')
}

/// The name in what was recognized; None if that can't be one.
pub fn name(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split(|c| !in_word(c)).map(|w| w.trim_matches(['\'', '’', 'ʼ', '-'])).filter(|w| !w.is_empty()).collect();
    let name = words.join(" ");
    let letters = name.chars().filter(|c| c.is_alphanumeric()).count();
    // The longest is for languages without spaces, where a sentence looks like one word.
    ((1..=3).contains(&words.len()) && letters >= 3 && name.chars().count() <= 30).then_some(name)
}

/// Remembers it in `settings.heard`, in place of what was heard in that language before.
pub fn remember(heard: &mut Vec<String>, lang: &str, name: &str) {
    heard.retain(|e| e.split_once('=').is_none_or(|(l, _)| l.trim() != lang));
    heard.push(format!("{lang}={name}"));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `heard` returns when these arrive, and whether it stopped listening.
    fn after(send: Vec<Outcome>) -> (Result<String, String>, bool) {
        let ((audio, cmds), (out, outcomes)) = (channel(), channel());
        send.into_iter().for_each(|o| out.send(o).unwrap());
        let r = heard(&audio, &outcomes, Duration::from_millis(20), Duration::from_millis(60));
        (r, matches!(cmds.try_recv(), Ok(Cmd::Stop(_))))
    }

    #[test]
    fn waits_for_the_name_but_not_forever() {
        assert_eq!(after(vec![Outcome::Live("Jar".into()), Outcome::Text("Jarvis.".into(), "en".into(), String::new())]).0, Ok("Jarvis".into()));
        let failed = vec![Outcome::Cancelled, Outcome::Problem("Microphone: none found".into())];
        assert_eq!(after(failed), (Err("Microphone: none found".into()), false));
        let (r, stopped) = after(Vec::new());
        assert!(r.is_err() && stopped);
    }

    #[test]
    fn keeps_what_belongs_to_a_name() {
        assert_eq!(name("«Мар'яна»!"), Some("Мар'яна".into()));
        assert_eq!(name("a=b - Jean-Luc"), Some("a b Jean-Luc".into()));
        assert_eq!(name("जार्विस।"), Some("जार्विस".into()));
    }
}
