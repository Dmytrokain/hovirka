//! The tray icon. GNOME shows it only with an extension; starting the app again opens the settings anyway.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem};

use super::{APP, quit};
use crate::{controller, settings};
use crate::icon::{self, State};
use crate::tr::tr;

struct Tray;

static HANDLE: OnceLock<Handle<Tray>> = OnceLock::new();
/// What is going on, and since when.
static STATE: Mutex<(State, Option<Instant>)> = Mutex::new((State::Idle, None));
/// Whether a conversation's microphone is open.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// The thread that redraws the icon, woken for a new state.
static DRAWER: OnceLock<Thread> = OnceLock::new();
/// Between two pictures of a moving icon.
const EVERY: Duration = Duration::from_millis(1000 / 6);

pub fn start() {
    match Tray.spawn() {
        Ok(h) => _ = HANDLE.set(h),
        Err(e) => return eprintln!("no tray icon: {e}"),
    }
    // On a thread of its own, because `update` waits for the tray; it sleeps while nothing moves.
    let drawer = thread::spawn(|| loop {
        update();
        if moving(STATE.lock().unwrap().0) {
            thread::park_timeout(EVERY);
        } else {
            thread::park();
        }
    });
    _ = DRAWER.set(drawer.thread().clone());
}

/// May be called from any thread, often and again: it only wakes the drawing thread.
pub fn show_state(state: State) {
    let mut now = STATE.lock().unwrap();
    if now.0 == state {
        return;
    }
    *now = (state, Some(Instant::now()));
    drop(now);
    wake();
}

/// May be called from any thread too; the menu is built again with the icon.
pub fn show_recording(on: bool) {
    RECORDING.store(on, Relaxed);
    wake();
}

fn wake() {
    if let Some(t) = DRAWER.get() {
        t.unpark();
    }
}

fn moving(state: State) -> bool {
    state.moves() && settings::get().moving
}

/// The icon at this size: ARGB, on the dark square of the app's logo, as nothing says what color the panel is.
fn picture(size: usize, state: State, time: f32) -> Icon {
    const BACK: [u8; 3] = [0x16, 0x23, 0x4A];
    let inner = size * 13 / 16;
    let margin = (size - inner) / 2;
    let mut drawn = icon::draw(inner, state, time, [255; 3]);
    if RECORDING.load(Relaxed) {
        icon::dot(&mut drawn, inner);
    }
    let (half, radius) = (size as f32 / 2.0, size as f32 * 0.23);
    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            // How far past the straight sides, towards a rounded corner.
            let past = |at: usize| ((at as f32 + 0.5 - half).abs() - (half - radius)).max(0.0);
            let cover = (radius + 0.5 - past(x).hypot(past(y))).clamp(0.0, 1.0);
            let inside = (margin..margin + inner).contains(&x) && (margin..margin + inner).contains(&y);
            let p = if inside { &drawn[((y - margin) * inner + x - margin) * 4..][..4] } else { &[0; 4][..] };
            let a = p[3] as f32 / 255.0;
            data.push((cover * 255.0).round() as u8);
            data.extend([0, 1, 2].map(|i| (BACK[i] as f32 + (p[i] as f32 - BACK[i] as f32) * a).round() as u8));
        }
    }
    Icon { width: size as i32, height: size as i32, data }
}

/// The desktop keeps the menu as it was built, so this has it built again.
pub fn update() {
    if let Some(h) = HANDLE.get() {
        h.update(|_| {});
    }
}

fn item(label: &str, enabled: bool, activate: fn()) -> MenuItem<Tray> {
    StandardItem { label: label.into(), enabled, activate: Box::new(move |_, _| activate()), ..Default::default() }.into()
}

impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "hovirka".into()
    }

    fn title(&self) -> String {
        APP.into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let (state, since) = *STATE.lock().unwrap();
        let time = since.filter(|_| moving(state)).map_or(0.0, |t| t.elapsed().as_secs_f32());
        [22, 44].map(|size| picture(size, state, time)).into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        let title = if RECORDING.load(Relaxed) { tr("Hovirka is recording a conversation").into() } else { String::new() };
        ksni::ToolTip { title, ..Default::default() }
    }

    fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
        controller::open_settings();
    }

    fn menu(&self) -> Vec<MenuItem<Tray>> {
        let mut m: Vec<_> = controller::summary().iter().map(|l| item(l, false, || {})).collect();
        m.push(MenuItem::Separator);
        m.push(item(tr("Settings…"), true, controller::open_settings));
        // Always on: the menu isn't rebuilt when there is a first text.
        m.push(item(tr("Type last text again"), true, || {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(300)); // until the focus is back
                controller::type_last_again();
            });
        }));
        m.push(item(tr("Conversations…"), true, controller::open_talks));
        if controller::recording_talk() {
            m.push(item(tr("Finish recording the conversation"), true, controller::finish_talk));
        }
        m.push(item(tr("Quit"), true, || quit()));
        m
    }
}
