//! Small signs that Hovirka is there: how it greets, the card after the first dictation, and how much was dictated. Only
//! numbers are kept, in a file of their own that only the running app writes.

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
pub fn greeting(_now: &Now, _last: Option<i64>) -> &'static str {
    todo!()
}

/// How many words a text has. Where a language has no spaces, two letters count as one.
#[allow(dead_code)]
pub fn words(_text: &str, _lang: &str) -> u64 {
    todo!()
}

#[allow(dead_code)]
impl Counts {
    /// Counts a text that was typed, and returns the title and the note of a card, if this one deserves it: translated.
    pub fn typed(&mut self, _words: u64, _milestones: bool) -> Option<(String, String)> {
        todo!()
    }

    pub fn format(&self) -> String {
        todo!()
    }

    /// Leaves out what it doesn't know.
    pub fn parse(_text: &str) -> Counts {
        todo!()
    }
}
