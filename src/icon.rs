//! The icon in the tray or the menu bar, drawn here so that it can move: brackets with a wave, which is still while the
//! app waits, lively while it listens, and a spark while a service rewrites.

use crate::look::Rgb;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Idle,
    Listening,
    /// The text is being recognized.
    Thinking,
    /// A service is rewriting.
    Ai,
    Paused,
}

#[allow(dead_code)]
impl State {
    /// Whether its picture changes with time.
    pub fn moves(self) -> bool {
        todo!()
    }
}

/// `size` by `size` pixels: red, green, blue and alpha, the colors not multiplied by alpha. `ink` is for the brackets,
/// white on a dark bar and black on a light one. `time` in seconds.
#[allow(dead_code)]
pub fn draw(_size: usize, _state: State, _time: f32, _ink: Rgb) -> Vec<u8> {
    todo!()
}
