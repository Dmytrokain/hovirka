//! Typing with XTEST.
//!
//! X11 can only press keys, not send characters. So the characters needed are put on keys the keyboard layout leaves
//! empty, those keys are pressed, and then they are emptied again.

use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GetKeyboardMappingReply, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask, Window};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::{Any, TYPING};

const SHIFT: u32 = 0xFFE1;
const RETURN: u32 = 0xFF0D;
const BACKSPACE: u32 = 0xFF08;

pub fn type_text(text: &str) {
    if let Err(e) = type_all(text) {
        eprintln!("typing: {e}");
    }
    TYPING.store(false, Relaxed);
}

/// Presses Backspace that many times. False if that didn't work.
pub fn backspace(characters: usize) -> bool {
    let done = erase(characters);
    if let Err(e) = &done {
        eprintln!("typing: {e}");
    }
    TYPING.store(false, Relaxed);
    done.is_ok()
}

fn keysym(c: char) -> u32 {
    match c as u32 {
        u @ (0x20..=0x7E | 0xA0..=0xFF) => u,
        u => 0x0100_0000 | u,
    }
}

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// With Ctrl or Alt still down, letters would act as shortcuts, and Backspace would take whole words. Not forever,
/// but then nothing is typed: the words are kept as the last text.
fn wait_for_modifiers(conn: &RustConnection, root: Window) -> Any<()> {
    let held = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4 | KeyButMask::MOD5;
    let since = Instant::now();
    while u16::from(conn.query_pointer(root)?.reply()?.mask) & u16::from(held) != 0 {
        if since.elapsed() > Duration::from_secs(10) {
            return Err("Ctrl, Alt, Shift or Super stays down".into()); // not translated
        }
        pause(10);
    }
    Ok(())
}

/// Presses and releases a key, with the others held around it.
fn tap(conn: &RustConnection, root: Window, held: &[u8], key: u8) -> Any<()> {
    let down = held.iter().chain([&key]).map(|&k| (KEY_PRESS_EVENT, k));
    let up = [&key].into_iter().chain(held).map(|&k| (KEY_RELEASE_EVENT, k));
    for (kind, k) in down.chain(up) {
        conn.xtest_fake_input(kind, k, 0, root, 0, 0, 0)?;
    }
    conn.sync()?;
    pause(2);
    Ok(())
}

/// The key that the layout has for this, without modifiers.
fn keycode(map: &GetKeyboardMappingReply, min: u8, keysym: u32) -> Any<u8> {
    let at = map.keysyms.chunks(map.keysyms_per_keycode as usize).position(|k| k.first() == Some(&keysym));
    Ok(min + at.ok_or("the keyboard layout lacks a key")? as u8)
}

fn erase(characters: usize) -> Any<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    wait_for_modifiers(&conn, root)?;
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let key = keycode(&map, min, BACKSPACE)?;
    TYPING.store(true, Relaxed);
    for _ in 0..characters {
        tap(&conn, root, &[], key)?;
    }
    pause(60); // the presses come back to us meanwhile, and are still known as our own
    Ok(())
}

fn type_all(text: &str) -> Any<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    wait_for_modifiers(&conn, root)?;
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = map.keysyms_per_keycode;
    let free: Vec<u8> = map.keysyms.chunks(per as usize).zip(min..=max).filter(|(k, _)| k.iter().all(|s| *s == 0)).map(|(_, c)| c).collect();
    if free.is_empty() {
        return Err("the keyboard layout has no empty keys".into());
    }

    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    // Enter alone could send a half-finished chat message. Looked up only if needed: a layout may lack these keys.
    let line_break = if text.contains('\n') { Some((keycode(&map, min, SHIFT)?, keycode(&map, min, RETURN)?)) } else { None };
    let mut rest: Vec<char> = text.chars().filter(|&c| c == '\n' || !c.is_control()).collect();
    let mut used = 0;
    while !rest.is_empty() {
        // As much of the text as the empty keys have room for.
        let mut keys: HashMap<char, u8> = HashMap::new();
        let mut n = 0;
        for &c in &rest {
            if c != '\n' && !keys.contains_key(&c) {
                let Some(&k) = free.get(keys.len()) else { break };
                keys.insert(c, k);
            }
            n += 1;
        }
        for (&c, &k) in &keys {
            // The same with and without Shift, so Caps Lock changes nothing.
            conn.change_keyboard_mapping(1, k, 2, &[keysym(c), keysym(c)])?;
        }
        used = used.max(keys.len());
        conn.sync()?;
        pause(60); // programs have to notice the new keys first
        TYPING.store(true, Relaxed);
        for c in rest.drain(..n) {
            match line_break {
                Some((shift, enter)) if c == '\n' => tap(&conn, root, &[shift], enter)?,
                _ => tap(&conn, root, &[], keys[&c])?,
            }
        }
        pause(60); // and have to look up the keys before they change again
        TYPING.store(false, Relaxed);
    }
    for k in &free[..used] {
        conn.change_keyboard_mapping(1, *k, per, &vec![0; per as usize])?;
    }
    conn.sync()?;
    Ok(())
}
