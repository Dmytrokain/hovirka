//! The pictures of the menu bar icon. Swift puts them on the item, and runs a timer while they move.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;

use super::tad_ui_icon;
use crate::icon::{self, State};
use crate::settings;

/// What is going on, and since when.
static STATE: Mutex<(State, Option<Instant>)> = Mutex::new((State::Idle, None));

/// Whether a conversation's microphone is open: a red dot, on whatever picture there is.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// May be called from any thread.
pub fn show_recording(on: bool) {
    if RECORDING.swap(on, Relaxed) != on {
        super::super::on_main(|_| unsafe { tad_ui_icon() });
    }
}

/// Whether the icon has the dot, which it also has to be called by.
#[unsafe(no_mangle)]
pub extern "C" fn tad_talk_dot() -> bool {
    RECORDING.load(Relaxed)
}

/// May be called from any thread, often and again: it only hands the state to the main thread.
pub fn show_state(state: State) {
    let mut now = STATE.lock().unwrap();
    if now.0 == state {
        return;
    }
    *now = (state, Some(Instant::now()));
    drop(now);
    super::super::on_main(|_| unsafe { tad_ui_icon() });
}

/// Draws the picture of this moment into `pixels`, `size` by `size` of them as `icon::draw` gives, for a dark or a light
/// menu bar. Returns 0 at rest and 1 when paused, with nothing drawn, as the icon is a template then; 2 for a picture
/// that stays, and 3 for one to draw again soon. With the red dot it's always drawn, as a template has no colors.
#[unsafe(no_mangle)]
pub extern "C" fn tad_icon(pixels: *mut u8, size: i32, dark: bool) -> i32 {
    let (state, since) = *STATE.lock().unwrap();
    let dot = RECORDING.load(Relaxed);
    match state {
        State::Idle if !dot => return 0,
        State::Paused if !dot => return 1,
        _ => {}
    }
    let moving = state.moves() && settings::get().moving && !crate::platform::still();
    let time = since.filter(|_| moving).map_or(0.0, |t| t.elapsed().as_secs_f32());
    let ink = if dark { [255; 3] } else { [0x1A; 3] };
    let size = size.max(0) as usize;
    let mut drawn = icon::draw(size, state, time, ink);
    if dot {
        icon::dot(&mut drawn, size);
    }
    // Swift gives room for four bytes to each pixel.
    unsafe { std::slice::from_raw_parts_mut(pixels, drawn.len()) }.copy_from_slice(&drawn);
    if moving { 3 } else { 2 }
}
