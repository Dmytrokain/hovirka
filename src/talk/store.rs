//! The saved conversations: a text file for each. Only ever added to, so that nothing said is lost if the app ends,
//! and the window can name or correct a conversation while the app is still writing it.

use std::path::PathBuf;

use super::sum::Summary;
use super::{Line, Who};

/// How long the texts are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Keep {
    #[default]
    Always,
    Month,
    /// Until the app quits.
    Session,
}

/// Something added to a conversation's file.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Said(Line),
    Title(String),
    /// The name of one side.
    Name(Who, String),
    /// What a line should say, by its place.
    Fix(usize, String),
    Summary(Summary),
    /// Recording is over, after this many seconds.
    Ended(f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Talk {
    /// The name of its file, without the ending.
    pub id: String,
    /// The local time it began at, as "2027-01-31 18:05".
    pub began: String,
    /// Empty until the user gives one.
    pub title: String,
    /// What the user calls each side; empty for "me" and "others".
    pub me: String,
    pub others: String,
    /// In the order they were said, whatever order they were written in.
    pub lines: Vec<Line>,
    pub summary: Option<Summary>,
    /// None while it's being recorded, or if the app ended meanwhile.
    pub ended: Option<f32>,
}

impl Talk {
    /// Everything as text, to copy or save: a line for each, with its time and who said it.
    pub fn text(&self) -> String {
        todo!()
    }

    /// How long it took, in seconds: to the last words if it never properly ended.
    pub fn secs(&self) -> f32 {
        todo!()
    }
}

/// One line of the file, with its line break.
pub fn format(_change: &Change) -> String {
    todo!()
}

/// Reads a file. What can't be understood, such as half a line written as the power went, is skipped.
pub fn parse(_id: &str, _file: &str) -> Talk {
    todo!()
}

/// The folder with the conversations.
#[derive(Clone)]
pub struct Store {
    pub folder: PathBuf,
}

impl Store {
    /// Begins a conversation at this local time, and returns its id. Two in the same minute are two.
    pub fn begin(&self, _began: &str) -> Result<String, String> {
        todo!()
    }

    pub fn add(&self, _id: &str, _change: &Change) -> Result<(), String> {
        todo!()
    }

    pub fn read(&self, _id: &str) -> Option<Talk> {
        todo!()
    }

    /// The newest first.
    pub fn all(&self) -> Vec<Talk> {
        todo!()
    }

    pub fn delete(&self, _id: &str) -> Result<(), String> {
        todo!()
    }

    /// Deletes what is kept no longer, but never the conversation `now`. `today`: see `clock::Now::days`. `quitting`: the app ends.
    pub fn forget(&self, _keep: Keep, _today: i64, _quitting: bool, _now: Option<&str>) {
        todo!()
    }
}
