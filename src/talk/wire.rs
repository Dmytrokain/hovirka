//! Between the window and the running app, which records: on Windows and Linux they are two processes. Two small files in
//! the conversations' folder, the same on every system: what the window asks, and what the app is doing.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

use super::store::{escape, fields, make_folder, private, seconds};

/// An order older than this isn't carried out.
const ORDER_LASTS: Duration = Duration::from_secs(5);
/// The app tells more often than this while it records.
const NOW_LASTS: Duration = Duration::from_secs(3);

/// What the window asks the app to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Start,
    Pause,
    Resume,
    Finish,
}

/// What the app is doing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    /// The conversation being recorded, or the last one.
    pub id: String,
    pub recording: bool,
    pub paused: bool,
    /// No sound is heard anymore, only the last words are still being written.
    pub finishing: bool,
    pub secs: f32,
    /// How loud each side is now, 0 to 1: me, the others.
    pub levels: [f32; 2],
    /// Nothing was heard from the others for a minute.
    pub others_quiet: bool,
    /// What went wrong, in the user's language.
    pub problem: String,
}

/// Asks the running app. A newer order replaces one that wasn't taken yet.
#[cfg_attr(target_os = "macos", allow(dead_code))] // the window and the app are one there
pub fn ask(folder: &Path, order: &Order) -> Result<(), String> {
    let word = match order {
        Order::Start => "start",
        Order::Pause => "pause",
        Order::Resume => "resume",
        Order::Finish => "finish",
    };
    write(folder, "ask", word)
}

/// The order, if there is a new one; it's gone then. One older than a few seconds is only removed: nobody waits for it now.
#[cfg_attr(target_os = "macos", allow(dead_code))] // orders come from within there
pub fn take(folder: &Path) -> Option<Order> {
    // Moved aside first, so that one asked meanwhile isn't removed unread.
    let taken = folder.join("ask.taken");
    fs::rename(folder.join("ask"), &taken).ok()?;
    let late = older(&taken, ORDER_LASTS);
    let word = fs::read_to_string(&taken);
    _ = fs::remove_file(&taken);
    match word.ok().filter(|_| !late)?.as_str() {
        "start" => Some(Order::Start),
        "pause" => Some(Order::Pause),
        "resume" => Some(Order::Resume),
        "finish" => Some(Order::Finish),
        _ => None,
    }
}

/// Says what the app is doing. Called several times a second while recording.
pub fn tell(folder: &Path, now: &Now) -> Result<(), String> {
    let flag = |b: bool| u8::from(b);
    let line = format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        escape(&now.id),
        flag(now.recording),
        flag(now.paused),
        now.secs,
        now.levels[0],
        now.levels[1],
        flag(now.others_quiet),
        escape(&now.problem),
        flag(now.finishing)
    );
    write(folder, "now", &line)
}

/// What the app is doing. If it stopped telling, it isn't recording.
pub fn now(folder: &Path) -> Now {
    let path = folder.join("now");
    let line = fs::read_to_string(&path).unwrap_or_default();
    let [id, recording, paused, secs, me, others, quiet, problem, finishing] = &fields(&line)[..] else { return Now::default() };
    let number = |s: &str| seconds(s).unwrap_or(0.0);
    Now {
        id: id.clone(),
        recording: recording == "1" && !older(&path, NOW_LASTS),
        paused: paused == "1",
        finishing: finishing == "1",
        secs: number(secs),
        levels: [number(me), number(others)],
        others_quiet: quiet == "1",
        problem: problem.clone(),
    }
}

/// Whether the file was written longer ago than this. A time as far ahead counts too: the clock may have been set back.
fn older(path: &Path, than: Duration) -> bool {
    let Ok(at) = fs::metadata(path).and_then(|m| m.modified()) else { return true };
    SystemTime::now().duration_since(at).unwrap_or_else(|ahead| ahead.duration()) > than
}

/// Writes a file in one step, so the other side never reads half of it.
fn write(folder: &Path, name: &str, text: &str) -> Result<(), String> {
    let new = folder.join(format!("{name}.new"));
    let step = || -> io::Result<()> {
        make_folder(folder)?;
        private().write(true).create(true).truncate(true).open(&new)?.write_all(text.as_bytes())?;
        // Windows refuses for a moment if the other side is just reading the old one.
        let mut tries = 0;
        loop {
            match fs::rename(&new, folder.join(name)) {
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied && tries < 20 => tries += 1,
                done => return done,
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    step().map_err(|e| e.to_string())
}
