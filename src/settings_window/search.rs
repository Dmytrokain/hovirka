//! Finding a setting by a word: the box above the sections.

/// A setting that can be found.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// As it's written in the window, in English: show it through `tr`.
    pub title: &'static str,
    /// The section it's in: see `Tab::named`.
    pub tab: &'static str,
}

/// The settings with these words, in the language of the windows or in English. None for an empty search.
#[allow(dead_code)]
pub fn find(_typed: &str) -> Vec<Entry> {
    todo!()
}
