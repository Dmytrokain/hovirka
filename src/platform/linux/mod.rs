//! Linux with X11: XInput 2 for the keys and the mouse's buttons, XTEST for typing, a plain X window for the label,
//! and a StatusNotifierItem tray icon. On Wayland this only reaches programs that run through XWayland.

mod apps;
mod label;
mod record;
mod tray;
mod typing;
mod update;

pub use apps::open_apps;
use std::ffi::{c_int, c_void};
use std::io::Read;
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::Relaxed};

use x11rb::connection::Connection;
use x11rb::properties::WmClass;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, GrabMode, ModMask, Window};
use x11rb::rust_connection::RustConnection;

use super::{APP, single};
use crate::keys::{ALT, CTRL, KEYS, META, SHIFT};
use crate::{controller, settings};
use crate::tr::{fill, tr};
pub use single::quit_running;
pub use record::{record, recording_elsewhere};
pub use tray::{show_recording, show_state};
pub use typing::{backspace, type_text};

/// The connection that watches the keys.
static X: OnceLock<(RustConnection, u32)> = OnceLock::new();
/// While typing, key events are our own.
static TYPING: AtomicBool = AtomicBool::new(false);

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf");

type Any<T> = Result<T, Box<dyn std::error::Error>>;

pub fn run(first_run: bool) -> Result<(), String> {
    if !single::start(|| quit())? {
        return Ok(());
    }
    if std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland") { // not translated
        // In the background: it may wait for the user.
        std::thread::spawn(|| message(tr("This is a Wayland session, where dictation only works in some programs. To use it everywhere, choose an X11 (Xorg) session when you sign in.")));
    }
    quit_on_sigterm();
    watch(first_run).map_err(|e| {
        // Signing out can take the display away first.
        controller::quit_talk();
        fill("Can't use the X11 display: {error}", &[("error", &e.to_string())])
    })
}

/// Ends the app, once a conversation being recorded is written down.
fn quit() -> ! {
    controller::quit_talk();
    single::exit()
}

/// The write end of the pipe that says the system wants the app gone.
static TERMINATE: AtomicI32 = AtomicI32::new(-1);

/// Shutting down or signing out sends SIGTERM, which would end the app in the middle of a conversation.
fn quit_on_sigterm() {
    const SIGTERM: c_int = 15;
    unsafe extern "C" {
        fn signal(signal: c_int, handler: extern "C" fn(c_int)) -> usize;
        fn write(file: c_int, from: *const c_void, len: usize) -> isize;
    }
    // Only a write is safe in a signal's handler, so a thread waits for it.
    extern "C" fn terminate(_: c_int) {
        // SAFETY: one byte from a constant, into a pipe that stays open.
        unsafe { write(TERMINATE.load(Relaxed), b"q".as_ptr().cast(), 1) };
    }
    let Ok((mut wait, told)) = UnixStream::pair() else { return };
    TERMINATE.store(told.into_raw_fd(), Relaxed);
    std::thread::spawn(move || {
        if wait.read_exact(&mut [0]).is_ok() {
            quit();
        }
    });
    // SAFETY: the handler does nothing but the write.
    unsafe { signal(SIGTERM, terminate) };
}

fn watch(first_run: bool) -> Any<()> {
    let (conn, screen) = x11rb::connect(None)?;
    let root = conn.setup().roots[screen].root;
    _ = X.set((conn, root));
    let conn = &X.get().unwrap().0;
    conn.xinput_xi_query_version(2, 2)?.reply()?;
    // Raw events come wherever the focus is, and don't take the keys away from anyone.
    let mask = XIEventMask::RAW_KEY_PRESS | XIEventMask::RAW_KEY_RELEASE | XIEventMask::RAW_BUTTON_PRESS;
    conn.xinput_xi_select_events(root, &[EventMask { deviceid: Device::ALL_MASTER.into(), mask: vec![mask] }])?.check()?;

    controller::start(first_run);
    hotkeys_changed();
    tray::start();
    std::thread::spawn(update::watch);
    controller::show_news(first_run);
    if first_run {
        controller::open_setup();
    }
    loop {
        let (e, down) = match conn.wait_for_event()? {
            Event::XinputRawKeyPress(e) => (e, true),
            Event::XinputRawKeyRelease(e) => (e, false),
            // Buttons 4 to 7 are the wheel.
            Event::XinputRawButtonPress(e) if !(4..=7).contains(&e.detail) => {
                controller::clicked();
                continue;
            }
            _ => continue,
        };
        if !TYPING.load(Relaxed) {
            let _: &xinput::RawKeyPressEvent = &e;
            controller::key_event(e.detail, down);
        }
    }
}

/// The window in front, as the window manager says.
fn active_window() -> Option<(&'static RustConnection, Window)> {
    let (conn, root) = X.get()?;
    let property = conn.intern_atom(false, b"_NET_ACTIVE_WINDOW").ok()?.reply().ok()?.atom;
    let value = conn.get_property(false, *root, property, AtomEnum::WINDOW, 0, 1).ok()?.reply().ok()?;
    let window = value.value32()?.next().filter(|&w| w != x11rb::NONE)?;
    Some((conn, window))
}

/// The class of the window in front, such as "firefox" or "TelegramDesktop".
pub fn active_app() -> Option<String> {
    let (conn, window) = active_window()?;
    let class = WmClass::get(conn, window).ok()?.reply().ok()??;
    let name = String::from_utf8_lossy(class.class()).into_owned();
    (!name.is_empty()).then_some(name)
}

pub fn focus() -> Option<u64> {
    active_window().map(|(_, w)| w as u64)
}

/// Grabs the hotkeys that other programs shouldn't get; a combination's key only with its modifiers. Raw events keep reporting them to us.
pub fn hotkeys_changed() {
    tray::update(); // the menu names the keys, in the language of the windows
    let Some((conn, root)) = X.get() else { return };
    let s = settings::get();
    for k in KEYS.iter().filter(|k| k.modifier == 0) {
        _ = conn.ungrab_key(k.code as u8, *root, ModMask::ANY).map(|c| c.ignore_error());
        for h in s.binds.iter().map(|b| b.key).chain(s.undo_key).filter(|h| h.code == Some(k.code)) {
            for mods in grab_masks(h.with) {
                _ = conn.grab_key(false, *root, mods, k.code as u8, GrabMode::ASYNC, GrabMode::ASYNC).map(|c| c.ignore_error());
            }
        }
    }
    _ = conn.flush();
}

/// What to grab a key with: any modifiers for a key alone. A combination's, also with Caps Lock and Num Lock on, as
/// X11 counts them as modifiers.
fn grab_masks(with: u8) -> Vec<ModMask> {
    if with == 0 {
        return vec![ModMask::ANY];
    }
    let kinds = [(CTRL, ModMask::CONTROL), (ALT, ModMask::M1), (SHIFT, ModMask::SHIFT), (META, ModMask::M4)];
    let mask = kinds.iter().filter(|k| with & k.0 != 0).fold(0, |all, k| all | u16::from(k.1));
    let locks = [0, u16::from(ModMask::LOCK), u16::from(ModMask::M2), u16::from(ModMask::LOCK) | u16::from(ModMask::M2)];
    locks.iter().map(|l| ModMask::from(mask | l)).collect()
}

pub fn hotkey_pressed() {}

/// X11 has no setting to switch animations off that all desktops share.
pub fn still() -> bool {
    false
}

pub fn label() -> Result<label::Label, String> {
    label::Label::new().map_err(|e| e.to_string())
}

pub fn is_down(code: u32) -> Option<bool> {
    let keys = X.get()?.0.query_keymap().ok()?.reply().ok()?.keys;
    Some(keys[code as usize / 8] & (1 << (code % 8)) != 0)
}

/// Such as "Ubuntu 24.04.1 LTS, x11".
pub fn system() -> String {
    let all = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = all.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or("Linux", |n| n.trim_matches('"')); // not translated
    format!("{name}, {}", std::env::var("XDG_SESSION_TYPE").unwrap_or_default()) // not translated
}

pub use crate::crash::named_calls as calls;

pub fn message(text: &str) {
    eprintln!("{APP}: {text}");
    let tries: [&[&str]; 3] = [&["zenity", "--info", "--title", APP, "--text", text], &["kdialog", "--title", APP, "--msgbox", text], &["notify-send", APP, text]];
    for t in tries {
        let quiet = Command::new(t[0]).args(&t[1..]).stdout(Stdio::null()).stderr(Stdio::null()).status();
        if quiet.is_ok_and(|s| s.success()) {
            return;
        }
    }
}

/// The desktop decides which window is in front.
pub fn show_settings_window() {}

fn folder(var: &str, home: &str) -> PathBuf {
    let base = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute());
    base.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(home)).join("hovirka") // not translated
}

pub fn settings_dir() -> PathBuf {
    folder("XDG_CONFIG_HOME", ".config") // not translated
}

pub fn data_dir() -> PathBuf {
    folder("XDG_DATA_HOME", ".local/share") // not translated
}

pub fn locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty())) // not translated
}

/// The language of the desktop.
pub fn ui_language() -> Option<String> {
    locale()
}

pub fn curl() -> Command {
    Command::new("curl")
}

fn autostart_file() -> PathBuf {
    settings_dir().parent().unwrap().join("autostart/hovirka.desktop")
}

pub fn autostart() -> bool {
    autostart_file().exists()
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let f = autostart_file();
    let r = if on {
        // An AppImage's own path, not the place it's unpacked to.
        let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).or(std::env::current_exe().ok()).unwrap_or_default(); // not translated
        let text = format!("[Desktop Entry]\nType=Application\nName={APP}\nExec=\"{}\"\nIcon=hovirka\n", exe.display());
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, text))
    } else {
        std::fs::remove_file(f)
    };
    r.map_err(|e| e.to_string())
}
