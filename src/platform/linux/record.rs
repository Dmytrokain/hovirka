//! Choosing a hotkey: the keyboard is grabbed. The running app, in another process, still sees the raw events, so a file
//! in the settings' folder tells it not to begin a dictation.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, GrabStatus};
use x11rb::rust_connection::RustConnection;

use super::super::{LET_GO, RECORD_FOR, Recording};
use super::{Any, settings_dir};
use crate::tr::{fill, tr};

/// There while keys are recorded.
fn file() -> PathBuf {
    settings_dir().join("recording")
}

/// An old file is left over from a settings window that crashed.
pub fn recording_elsewhere() -> bool {
    let age = std::fs::metadata(file()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok());
    age.is_some_and(|a| a < RECORD_FOR + LET_GO)
}

pub fn record(mut on_key: impl FnMut(u32, bool) + Send + 'static) -> Result<Recording, String> {
    let conn = grab().map_err(|e| fill("Could not listen to the keyboard: {error}", &[("error", &e.to_string())]))?;
    _ = std::fs::create_dir_all(settings_dir());
    std::fs::write(file(), "").map_err(|e| fill("Can't write {file}: {error}", &[("file", &file().display().to_string()), ("error", &e.to_string())]))?;
    let over = Arc::new(AtomicBool::new(false));
    let ended = over.clone();
    std::thread::spawn(move || {
        if let Err(e) = listen(&conn, &ended, &mut on_key) {
            eprintln!("recording: {e}");
        }
        // Dropping the connection gives the keyboard back.
        drop(conn);
        std::thread::sleep(Duration::from_millis(100)); // the app reads the last releases meanwhile
        _ = std::fs::remove_file(file());
    });
    Ok(Recording(over))
}

fn grab() -> Any<RustConnection> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    // Another grab, such as the menu's that was clicked, may take a moment to end.
    for _ in 0..20 {
        let reply = conn.grab_keyboard(false, root, x11rb::CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)?.reply()?;
        if reply.status == GrabStatus::SUCCESS {
            return Ok(conn);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(tr("another program holds it").into())
}

fn listen(conn: &RustConnection, over: &AtomicBool, on_key: &mut dyn FnMut(u32, bool)) -> Any<()> {
    let since = Instant::now();
    // Another window clicked meanwhile ends it: what is typed there isn't a choice.
    let focus = || -> Any<u32> { Ok(conn.get_input_focus()?.reply()?.focus) };
    let chosen_in = focus()?;
    while !over.load(Relaxed) && since.elapsed() < RECORD_FOR && focus()? == chosen_in {
        match conn.poll_for_event()? {
            Some(Event::KeyPress(e)) => on_key(e.detail as u32, true),
            // Auto-repeat sends releases too, with the key still down.
            Some(Event::KeyRelease(e)) if !any_down(conn, Some(e.detail))? => on_key(e.detail as u32, false),
            Some(_) => {}
            None => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    // What is still held would reach the program in front.
    let ended = Instant::now();
    while any_down(conn, None)? && ended.elapsed() < LET_GO {
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

/// Whether this key, or any key, is down.
fn any_down(conn: &RustConnection, key: Option<u8>) -> Any<bool> {
    let keys = conn.query_keymap()?.reply()?.keys;
    Ok(match key {
        Some(k) => keys[k as usize / 8] & (1 << (k % 8)) != 0,
        None => keys.iter().any(|&b| b != 0),
    })
}
