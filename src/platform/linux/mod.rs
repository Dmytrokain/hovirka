//! Linux with X11: XInput 2 for the keys and the mouse's buttons, XTEST for typing, a plain X window for the label,
//! and a StatusNotifierItem tray icon. On Wayland this only reaches programs that run through XWayland.

mod label;
mod tray;
mod typing;
mod update;

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use x11rb::connection::Connection;
use x11rb::properties::WmClass;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _, Device, EventMask, XIEventMask};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, GrabMode, ModMask, Window};
use x11rb::rust_connection::RustConnection;

use super::{APP, single};
use crate::keys::{KEYS, Hotkey};
use crate::{controller, settings};
pub use single::quit_running;
pub use typing::{backspace, type_text};

/// The connection that watches the keys.
static X: OnceLock<(RustConnection, u32)> = OnceLock::new();
/// While typing, key events are our own.
static TYPING: AtomicBool = AtomicBool::new(false);

/// Regular and bold, for the settings window.
pub const UI_FONTS: (&str, &str) = ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf");

type Any<T> = Result<T, Box<dyn std::error::Error>>;

pub fn run(first_run: bool) -> Result<(), String> {
    if !single::start(|| single::exit())? {
        return Ok(());
    }
    if std::env::var("XDG_SESSION_TYPE").is_ok_and(|t| t == "wayland") {
        // In the background: it may wait for the user.
        std::thread::spawn(|| message("This is a Wayland session, where dictation only works in some programs. To use it everywhere, choose an X11 (Xorg) session when you sign in."));
    }
    watch(first_run).map_err(|e| format!("Can't use the X11 display: {e}"))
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

    controller::start();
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

/// Grabs the hotkeys that other programs shouldn't get. Raw events keep reporting them to us.
pub fn hotkeys_changed() {
    let Some((conn, root)) = X.get() else { return };
    let s = settings::get();
    for k in KEYS.iter().filter(|k| k.modifier == 0) {
        let h = Hotkey::alone(k.code);
        _ = conn.ungrab_key(k.code as u8, *root, ModMask::ANY).map(|c| c.ignore_error());
        if s.binds.iter().any(|b| b.key == h) || s.undo_key == Some(h) {
            _ = conn.grab_key(false, *root, ModMask::ANY, k.code as u8, GrabMode::ASYNC, GrabMode::ASYNC).map(|c| c.ignore_error());
        }
    }
    _ = conn.flush();
}

pub fn hotkey_pressed() {}

pub fn label() -> Result<label::Label, String> {
    label::Label::new().map_err(|e| e.to_string())
}

pub fn is_down(code: u32) -> Option<bool> {
    let keys = X.get()?.0.query_keymap().ok()?.reply().ok()?.keys;
    Some(keys[code as usize / 8] & (1 << (code % 8)) != 0)
}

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
    base.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(home)).join("hovirka")
}

pub fn settings_dir() -> PathBuf {
    folder("XDG_CONFIG_HOME", ".config")
}

pub fn data_dir() -> PathBuf {
    folder("XDG_DATA_HOME", ".local/share")
}

pub fn locale() -> Option<String> {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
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
        let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).or(std::env::current_exe().ok()).unwrap_or_default();
        let text = format!("[Desktop Entry]\nType=Application\nName={APP}\nExec=\"{}\"\nIcon=hovirka\n", exe.display());
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, text))
    } else {
        std::fs::remove_file(f)
    };
    r.map_err(|e| e.to_string())
}
