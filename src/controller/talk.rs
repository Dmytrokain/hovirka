//! The conversation being recorded, on a thread of its own: takes the window's and the menu's orders, has the `Desk`
//! carry them out, and tells the window. The app records, so the window may be closed meanwhile.

use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Child;
#[cfg(target_os = "linux")]
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

#[cfg(windows)]
use crate::settings_window;
use crate::talk::desk::{Control, Desk};
use crate::talk::record::{Event, Recording};
use crate::talk::store::Store;
use crate::talk::wire::{self, Now, Order};
#[cfg(target_os = "linux")]
use crate::tr::fill;
use crate::tr::tr;
use crate::{clock, platform, settings};

/// How often the orders and the recording are looked at.
const LOOK: Duration = Duration::from_millis(200);
/// How long quitting waits for the last lines.
const LAST_LINES: Duration = Duration::from_secs(3);
/// And for the thread itself, which may be busy opening the devices. Less than `--quit` waits for the app.
const QUIT: Duration = Duration::from_secs(4);

enum Ask {
    /// From the Mac's window, which is in this process. There no order is taken from a file: any program could write it,
    /// and would get a recording made with this app's permissions.
    #[cfg(target_os = "macos")]
    Order(Order),
    Finish,
    /// The app quits: answer once all is written.
    Quit(Sender<()>),
}

static ASK: OnceLock<Sender<Ask>> = OnceLock::new();
/// Whether there is a conversation that can be finished, for the menu.
static RECORDING: AtomicBool = AtomicBool::new(false);

/// Where the conversations are, for the app and its windows.
pub fn talks_folder() -> PathBuf {
    platform::data_dir().join("talks") // not translated
}

#[cfg_attr(target_os = "macos", allow(dead_code))] // for the tray menu
pub fn recording_talk() -> bool {
    RECORDING.load(Relaxed)
}

/// An order from the window.
#[cfg(target_os = "macos")]
pub fn order_talk(order: Order) {
    _ = ASK.get().map(|a| a.send(Ask::Order(order)));
}

/// Finishes the conversation being recorded, if there is one. Doesn't wait.
#[cfg_attr(target_os = "macos", allow(dead_code))] // for the tray menu
pub fn finish_talk() {
    _ = ASK.get().map(|a| a.send(Ask::Finish));
}

/// Before the app ends: finishes a recording, waits a few seconds for its last lines, and deletes what is kept only
/// until then. Takes a while, so not for the thread with the keys while they are listened to.
pub fn quit_talk() {
    #[cfg(target_os = "linux")]
    if let Some(mut window) = WINDOW.lock().unwrap().take() {
        _ = window.kill();
        _ = window.wait();
    }
    let Some(ask) = ASK.get() else { return };
    let (done, wait) = channel();
    if ask.send(Ask::Quit(done)).is_ok() {
        _ = wait.recv_timeout(QUIT);
    }
}

/// The window as the app started it, which on Linux closes with the app. Windows finds it by its title.
#[cfg(target_os = "linux")]
static WINDOW: Mutex<Option<Child>> = Mutex::new(None);

/// Opens the window with the conversations.
#[cfg(target_os = "linux")]
pub fn open_talks() {
    let mut window = WINDOW.lock().unwrap();
    // Open already: only the desktop can bring it to the front.
    if window.as_mut().is_some_and(|w| matches!(w.try_wait(), Ok(None))) {
        return;
    }
    match std::env::current_exe().and_then(|e| std::process::Command::new(e).arg("--talks").spawn()) {
        Ok(child) => *window = Some(child),
        Err(e) => platform::message(&fill("Can't open the window: {error}", &[("error", &e.to_string())])),
    }
}

#[cfg(windows)]
pub fn open_talks() {
    if let Err(e) = settings_window::open("--talks") {
        platform::message(&e);
    }
}

/// The Mac's window is native.
#[cfg(target_os = "macos")]
#[cfg_attr(target_os = "macos", allow(dead_code))] // its panel opens it itself
pub fn open_talks() {
    platform::open_talks();
}

pub(super) fn start() {
    let (to, asks) = channel();
    _ = ASK.set(to);
    std::thread::spawn(move || run(asks));
}

/// What was last shown and told, so that nothing is done while nothing changes.
#[derive(Default)]
struct Told {
    now: Now,
    listening: bool,
    recording: bool,
}

impl Told {
    fn tell(&mut self, desk: &Desk, folder: &Path) {
        let (listening, recording) = (desk.listening(), desk.now().recording && !desk.finishing());
        if (listening, recording) != (self.listening, self.recording) {
            (self.listening, self.recording) = (listening, recording);
            RECORDING.store(recording, Relaxed);
            platform::show_recording(listening);
        }
        // While recording, each time, paused too: the window takes silence for the end.
        let now = desk.now();
        if now.recording || *now != self.now {
            self.now = now.clone();
            if let Err(e) = wire::tell(folder, now) {
                eprintln!("conversation: {e}");
            }
        }
    }
}

fn run(asks: Receiver<Ask>) {
    let folder = talks_folder();
    let store = Store { folder: folder.clone() };
    let mut desk = Desk::new(store.clone());
    let mut told = Told::default();
    let forget = |desk: &Desk, quitting| {
        let now = desk.now().recording.then_some(desk.now().id.as_str());
        store.forget(settings::get().talk_keep, clock::now().days, quitting, now);
    };
    // As when quitting: the app may have crashed the last time.
    forget(&desk, true);
    let mut day = clock::now().days;
    loop {
        let ask = asks.recv_timeout(LOOK);
        #[cfg(not(target_os = "macos"))]
        if let Some(order) = wire::take(&folder) {
            carry_out(&mut desk, order, &mut told);
        }
        match ask {
            #[cfg(target_os = "macos")]
            Ok(Ask::Order(order)) => carry_out(&mut desk, order, &mut told),
            Ok(Ask::Finish) => carry_out(&mut desk, Order::Finish, &mut told),
            Ok(Ask::Quit(done)) => {
                carry_out(&mut desk, Order::Finish, &mut told);
                let since = Instant::now();
                while desk.finishing() && since.elapsed() < LAST_LINES {
                    std::thread::sleep(Duration::from_millis(20));
                    desk.poll();
                }
                desk.cut_off();
                told.tell(&desk, &folder);
                forget(&desk, true);
                // The thread goes on: the system may yet change its mind about shutting down.
                _ = done.send(());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        desk.poll();
        told.tell(&desk, &folder);
        if clock::now().days != day {
            day = clock::now().days;
            forget(&desk, false);
        }
    }
}

fn carry_out(desk: &mut Desk, order: Order, told: &mut Told) {
    desk.order(order, &clock::stamp(), |events| {
        // The dot from before the microphone opens, which may take a while.
        told.listening = true;
        platform::show_recording(true);
        record(events)
    });
}

/// Starts recording as the settings say.
fn record(events: Sender<Event>) -> Result<Box<dyn Control>, String> {
    let s = settings::get();
    let mut langs: Vec<String> = s.talk_lang.map_or_else(|| s.binds.into_iter().map(|b| b.lang).collect(), |l| vec![l]);
    // Two keys may be for one language.
    let mut seen = Vec::new();
    langs.retain(|l| !seen.contains(l) && {
        seen.push(l.clone());
        true
    });
    if langs.is_empty() {
        return Err(tr("No languages chosen").to_string());
    }
    let recording = Recording::start(langs, s.mic, s.talk_echo, events)?;
    Ok(Box::new(recording))
}
