//! Short, quiet sounds as dictation begins, as the text is typed, and when something is wrong. They are made here, not
//! read from files.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Off,
    Drops,
    Soft,
    Wood,
}

impl Set {
    /// In the order they are offered in.
    pub const ALL: [Set; 4] = [Set::Off, Set::Drops, Set::Soft, Set::Wood];

    /// As in the settings file.
    pub fn id(self) -> &'static str {
        ["off", "drops", "soft", "wood"][self as usize]
    }

    /// In English: show it through `tr`.
    #[allow(dead_code)]
    pub fn name(self) -> &'static str {
        ["Off", "Drops", "Gentle", "Wood"][self as usize]
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    Start,
    Done,
    Problem,
}

/// The sound at this rate, one channel, -1 to 1. Empty for `Set::Off`.
#[allow(dead_code)]
pub fn samples(_set: Set, _sound: Sound, _rate: u32) -> Vec<f32> {
    todo!()
}

/// Plays it on the system's output, without waiting. Nothing happens if that isn't possible.
#[allow(dead_code)]
pub fn play(_set: Set, _sound: Sound) {
    todo!()
}
