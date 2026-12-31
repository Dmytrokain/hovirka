//! Small signs that Hovirka is there: how it greets, the card after the first dictation, and how much was dictated. Only
//! numbers are kept, in a file of their own that only the running app writes.

use crate::langs;
use crate::tr::{fill, tr};

/// How fast people type, in words a minute, to say how much typing was saved.
const TYPING: u64 = 40;

/// The date and the time where the user is.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    /// Days since some fixed day, to count the days between two dates.
    pub days: i64,
}

/// What is known of the user's dictations.
#[allow(dead_code)]
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    pub words: u64,
    /// Whether anything was ever dictated.
    pub begun: bool,
    /// `Now::days` of the latest start.
    pub last: Option<i64>,
}

/// The start card's title, in English: show it through `tr`. `last` is when the app was started before.
#[allow(dead_code)]
pub fn greeting(now: &Now, last: Option<i64>) -> &'static str {
    if now.month == 1 && now.day <= 3 {
        "Happy New Year!"
    } else if last.is_some_and(|last| now.days - last >= 7) {
        "Together again"
    } else if last != Some(now.days) && (5..12).contains(&now.hour) {
        "Good morning"
    } else {
        "Hovirka is with you"
    }
}

/// How many words a text has. Where a language has no spaces, two letters count as one.
#[allow(dead_code)]
pub fn words(text: &str, lang: &str) -> u64 {
    if langs::has_spaces(lang) {
        // A dash on its own isn't a word.
        text.split_whitespace().filter(|w| w.contains(char::is_alphanumeric)).count() as u64
    } else {
        (text.chars().filter(|c| c.is_alphanumeric()).count() as u64).div_ceil(2)
    }
}

/// The greatest milestone within so many words, or 0.
fn milestone(words: u64) -> u64 {
    match words {
        100_000.. => words - words % 100_000,
        50_000.. => 50_000,
        10_000.. => 10_000,
        1_000.. => 1_000,
        _ => 0,
    }
}

/// From 10 000 on, with spaces between thousands that don't break the line.
fn number(n: u64) -> String {
    let mut s = n.to_string();
    if n >= 10_000 {
        let mut at = s.len();
        while at > 3 {
            at -= 3;
            s.insert(at, '\u{a0}');
        }
    }
    s
}

/// How long typing so many words takes, roughly: in minutes, and from two hours on in hours.
fn typing_time(words: u64) -> String {
    let minutes = words.saturating_add(TYPING / 2) / TYPING;
    let (n, unit) = if minutes < 120 { (minutes, tr("minutes")) } else { ((minutes + 30) / 60, tr("hours")) };
    // Ukrainian has three forms, as for 1, 2 and 5, which the table gives with "|" between them. English has one here.
    let form = match (n % 10, n % 100) {
        (_, 11..=14) => 2,
        (1, _) => 0,
        (2..=4, _) => 1,
        _ => 2,
    };
    let unit = unit.split('|').nth(form).unwrap_or(unit);
    format!("{} {unit}", number(n))
}

#[allow(dead_code)]
impl Counts {
    /// Counts a text that was typed, and returns the title and the note of a card, if this one deserves it: translated.
    pub fn typed(&mut self, words: u64, milestones: bool) -> Option<(String, String)> {
        if words == 0 {
            return None;
        }
        let before = self.words;
        self.words = before.saturating_add(words);
        if !self.begun {
            self.begun = true;
            return Some((tr("It worked!").into(), tr("It works in any app").into()));
        }
        // Of several passed at once, only the greatest is told.
        let passed = milestone(self.words);
        (milestones && passed > before).then(|| (fill("{n} words already", &[("n", &number(passed))]), fill("That’s about {time} of typing", &[("time", &typing_time(passed))])))
    }

    pub fn format(&self) -> String {
        let last = self.last.map(|d| format!("last={d}\n")).unwrap_or_default();
        format!("words={}\nbegun={}\n{last}", self.words, self.begun)
    }

    /// Leaves out what it doesn't know.
    pub fn parse(text: &str) -> Counts {
        let mut c = Counts::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            match name {
                "words" => c.words = value.parse().unwrap_or_default(),
                "begun" => c.begun = value == "true",
                "last" => c.last = value.parse().ok(),
                _ => {}
            }
        }
        c
    }
}
