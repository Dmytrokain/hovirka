//! Records a conversation: opens both streams, keeps them open when a device changes, and hands out the lines.

use std::sync::mpsc::Sender;

use super::Line;

pub enum Event {
    Line(Line),
    /// Several times a second: seconds recorded, how loud each side is, and whether the others are silent for long.
    Now { secs: f32, levels: [f32; 2], others_quiet: bool },
    /// Recording goes on, but the user should know. In their language.
    Problem(String),
    /// The last line was handed out. With a problem, if that ended it.
    Ended(f32, Option<String>),
}

/// A conversation being recorded. Dropping it ends it, as `finish` does.
pub struct Recording {}

impl Recording {
    /// `langs`: the codes to choose from, or one. `mic`: as in the settings. `echo`: take the others out of the microphone.
    pub fn start(_langs: Vec<String>, _mic: Option<String>, _echo: bool, _events: Sender<Event>) -> Result<Recording, String> {
        todo!()
    }

    pub fn pause(&self, _on: bool) {
        todo!()
    }

    /// Stops listening at once. What was said already still comes, and then `Event::Ended`.
    pub fn finish(&self) {
        todo!()
    }
}
