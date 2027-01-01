//! Between the window and the running app, which records: on Windows and Linux they are two processes. Two small files in
//! the conversations' folder, the same on every system: what the window asks, and what the app is doing.

use std::path::Path;

/// What the window asks the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Start,
    Pause,
    Resume,
    Finish,
}

/// What the app is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// The conversation being recorded, or the last one.
    pub id: String,
    pub recording: bool,
    pub paused: bool,
    pub secs: f32,
    /// How loud each side is now, 0 to 1: me, the others.
    pub levels: [f32; 2],
    /// Nothing was heard from the others for a minute.
    pub others_quiet: bool,
    /// What went wrong, in the user's language.
    pub problem: String,
}

/// Asks the running app. A newer order replaces one that wasn't taken yet.
pub fn ask(_folder: &Path, _order: &Order) -> Result<(), String> {
    todo!()
}

/// The order, if there is a new one; it's gone then. One older than a few seconds is only removed: nobody waits for it now.
pub fn take(_folder: &Path) -> Option<Order> {
    todo!()
}

/// Says what the app is doing. Called several times a second while recording.
pub fn tell(_folder: &Path, _now: &Now) -> Result<(), String> {
    todo!()
}

/// What the app is doing. If it stopped telling, it isn't recording.
pub fn now(_folder: &Path) -> Now {
    todo!()
}
