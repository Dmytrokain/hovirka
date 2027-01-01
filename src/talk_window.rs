//! The window with the conversations on Windows and Linux, a process of its own (`--talks`). The running app records:
//! this window asks it to, and shows what it writes. macOS has a native one.

pub(crate) mod parts;

use std::path::PathBuf;

use eframe::egui::Ui;

use crate::settings::Settings;

pub(crate) struct TalkWindow {
    /// Whether this is a window on screen, which may open the microphone for its meter, start programs, call a service
    /// and save the settings. Not one that a test draws.
    real: bool,
}

impl TalkWindow {
    /// `folder`: where the conversations are.
    pub(crate) fn new(_folder: PathBuf, _s: Settings) -> TalkWindow {
        TalkWindow { real: false }
    }

    /// Everything in the window, for one frame.
    pub(crate) fn draw(&mut self, _ui: &mut Ui) {
        todo!()
    }
}

pub fn run() -> Result<(), String> {
    todo!()
}
