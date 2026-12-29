//! Typing with XTEST.
//!
//! X11 can only press keys, not send characters. So the characters needed are put on keys the keyboard layout leaves
//! empty, those keys are pressed, and then they are emptied again.

use std::collections::HashMap;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, KeyButMask};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::wrapper::ConnectionExt as _;

use super::{Any, TYPING};

pub fn type_text(text: &str) {
    if let Err(e) = type_all(text) {
        eprintln!("typing: {e}");
    }
    TYPING.store(false, Relaxed);
}

fn keysym(c: char) -> u32 {
    match c as u32 {
        u @ (0x20..=0x7E | 0xA0..=0xFF) => u,
        u => 0x0100_0000 | u,
    }
}

fn type_all(text: &str) -> Any<()> {
    let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    // With Ctrl or Alt still down, letters would act as shortcuts.
    let held = KeyButMask::SHIFT | KeyButMask::CONTROL | KeyButMask::MOD1 | KeyButMask::MOD4 | KeyButMask::MOD5;
    while u16::from(conn.query_pointer(root)?.reply()?.mask) & u16::from(held) != 0 {
        pause(10);
    }
    let (min, max) = (conn.setup().min_keycode, conn.setup().max_keycode);
    let map = conn.get_keyboard_mapping(min, max - min + 1)?.reply()?;
    let per = map.keysyms_per_keycode;
    let free: Vec<u8> = map.keysyms.chunks(per as usize).zip(min..=max).filter(|(k, _)| k.iter().all(|s| *s == 0)).map(|(_, c)| c).collect();
    if free.is_empty() {
        return Err("the keyboard layout has no empty keys".into());
    }

    let mut rest: Vec<char> = text.chars().filter(|c| !c.is_control()).collect();
    let mut used = 0;
    while !rest.is_empty() {
        // As much of the text as the empty keys have room for.
        let mut keys: HashMap<char, u8> = HashMap::new();
        let mut n = 0;
        for &c in &rest {
            if !keys.contains_key(&c) {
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
            for kind in [KEY_PRESS_EVENT, KEY_RELEASE_EVENT] {
                conn.xtest_fake_input(kind, keys[&c], 0, root, 0, 0, 0)?;
            }
            conn.sync()?;
            pause(2);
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
