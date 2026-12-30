//! The stage of the welcome tour and of "What's new": it plays what a feature does, and the user can try it. Only what
//! happens when is here, the same on every system; each system's window draws the `View`. Nothing is really heard.
#![allow(dead_code)]

use std::time::Duration;

use crate::cloud::Service;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Demo {
    Hold,
    Free,
    Line,
    Um,
    Undo,
    Name,
    Snippet,
    /// The user's own snippet, as they type it.
    Own,
    Friendlier,
    Shorter,
    English,
}

/// What the user chose beside the stage; it plays along.
#[derive(Clone, Debug)]
pub struct Options {
    /// Whether spoken commands are followed, and sounds of hesitation left out.
    pub commands: bool,
    pub fillers: bool,
    /// What the app is called; empty for its own name.
    pub name: String,
    pub service: Service,
    /// The user's own snippet. Empty for an example.
    pub say: String,
    pub types: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Plain,
    /// It will be followed, not typed.
    Command,
    /// The last word, which may still change.
    Unsure,
    /// It won't be typed.
    Skipped,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub look: Look,
}

/// What the stage shows at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub demo: Demo,
    /// The text in the program.
    pub typed: String,
    /// The words on screen.
    pub words: Vec<Word>,
    /// Beside the wave: "EN".
    pub lang: &'static str,
    /// Whether the key is down.
    pub lit: bool,
    /// How lively the wave is, from 0 to 1.
    pub loud: f32,
    /// What to do with the key.
    pub hint: &'static str,
    /// Whether anything will change without the user. If not, nothing has to be drawn again.
    pub moving: bool,
}

pub struct Stage {
    demos: &'static [Demo],
}

impl Stage {
    /// Plays the demos by itself, from `now` on. `still` is for users who want no animations: they see how each ends.
    pub fn new(demos: &'static [Demo], still: bool, now: Duration) -> Stage {
        _ = (still, now);
        Stage { demos }
    }

    /// The user chose this one, or changed something it shows.
    pub fn play(&mut self, demo: Demo, now: Duration) {
        _ = (demo, now);
    }

    /// The user's own press of the key, for `Hold` and `Free`. The others ignore it.
    pub fn press(&mut self, now: Duration) {
        _ = now;
    }

    pub fn release(&mut self, now: Duration) {
        _ = now;
    }

    pub fn view(&mut self, o: &Options, now: Duration) -> View {
        _ = (o, now);
        View { demo: self.demos[0], typed: String::new(), words: Vec::new(), lang: "EN", lit: false, loud: 0.0, hint: "", moving: false }
    }
}
