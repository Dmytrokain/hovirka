//! One running app per user: a socket that later starts, and `--quit`, talk to. For macOS and Linux.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::data_dir;
use crate::controller;

const SOCKET: &str = "tinyasr-dictate.sock"; // the app's first name

fn path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|d| d.is_dir());
    dir.unwrap_or_else(data_dir).join(SOCKET)
}

fn tell(path: PathBuf, what: &[u8]) -> Option<UnixStream> {
    let mut s = UnixStream::connect(path).ok()?;
    s.write_all(what).ok()?;
    Some(s)
}

/// False if the app is already running: it was told to show its settings. Else listens, and calls `quit` when asked to.
pub fn start(quit: fn()) -> Result<bool, String> {
    if tell(path(), b"s").is_some() {
        return Ok(false);
    }
    let p = path();
    _ = std::fs::create_dir_all(p.parent().unwrap());
    _ = std::fs::remove_file(&p); // left over
    let listener = UnixListener::bind(&p).map_err(|e| format!("Can't start: {e}"))?;
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let mut b = [0];
            _ = s.set_read_timeout(Some(Duration::from_secs(1)));
            match s.read(&mut b) {
                Ok(1) if b == *b"s" => controller::open_settings(),
                Ok(1) if b == *b"q" => quit(),
                _ => {}
            }
        }
    });
    Ok(true)
}

/// Tidies up and ends the app.
pub fn exit() -> ! {
    controller::close_settings();
    _ = std::fs::remove_file(path());
    std::process::exit(0)
}

/// Asks the running app to quit, and waits until it has: its end of the connection closes.
pub fn quit_running() {
    quit_at(path());
}

/// The same for an app whose socket is in this folder.
pub fn quit(folder: &Path) {
    quit_at(folder.join(SOCKET));
}

fn quit_at(path: PathBuf) {
    if let Some(mut s) = tell(path, b"q") {
        _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        _ = s.read(&mut [0]);
    }
}

pub fn already_running() -> bool {
    UnixStream::connect(path()).is_ok()
}
