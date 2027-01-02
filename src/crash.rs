//! The report of a crash. Whatever part of the app fails, it writes down where, and opens a small window, a process of its
//! own (`--crash`), from which the user can send the report to GitHub themselves. Nothing is sent without them.
//!
//! An error's own words may quote what was being worked on, such as a dictation, so only the part that can't is kept:
//! see `harmless`.

use std::panic::PanicHookInfo;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crate::talk::store::Keep;
use crate::tr::tr;
use crate::{controller, platform, settings};

const ISSUES: &str = "https://github.com/Dmytrokain/hovirka/issues/new";
/// Browsers and Windows take longer addresses too, but not everywhere.
const LONGEST: usize = 2000;

/// What ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ended {
    App,
    /// The app, while a conversation that stays was being recorded.
    Talk,
    /// One of its windows, which are processes of their own on Windows and Linux. Dictation goes on.
    Window,
}

impl Ended {
    const ALL: [(Ended, &str); 3] = [(Ended::App, "app"), (Ended::Talk, "talk"), (Ended::Window, "window")];

    pub fn named(name: &str) -> Ended {
        Ended::ALL.iter().find(|e| e.1 == name).map_or(Ended::App, |e| e.0)
    }

    pub fn title(self) -> &'static str {
        if self == Ended::Window { tr("A window closed because of an error") } else { tr("Hovirka stopped because of an error") }
    }

    pub fn about(self) -> &'static str {
        match self {
            Ended::App => tr("It’s not your fault. Your settings and texts are in place."),
            Ended::Talk => tr("The conversation you were recording is saved up to this moment."),
            Ended::Window => tr("It’s not your fault. Dictation goes on working."),
        }
    }
}

/// What is known of a crash.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub version: String,
    /// The file and the line.
    pub place: String,
    pub thread: String,
    pub reason: String,
    /// What was being called, the last first.
    pub calls: Vec<String>,
}

fn path() -> PathBuf {
    platform::data_dir().join("crash.txt")
}

/// From now on, a failure in any thread ends this process with a report. Without this, it would leave the icon in the
/// tray and dictation silently dead, or a window would just vanish.
pub fn watch(window: bool) {
    std::panic::set_hook(Box::new(move |p| {
        // Another thread may fail because of the first one, while that is being written down.
        static FIRST: AtomicBool = AtomicBool::new(true);
        if !FIRST.swap(false, Relaxed) {
            loop {
                std::thread::park();
            }
        }
        // No settings here, nor anything else with a lock: the thread that failed may hold it.
        let name = if window { Ended::Window } else if controller::recording_talk() { Ended::Talk } else { Ended::App };
        let name = Ended::ALL.iter().find(|e| e.0 == name).map_or("app", |e| e.1);
        let written = std::fs::create_dir_all(platform::data_dir()).and_then(|_| std::fs::write(path(), Report::of(p).write()));
        let opened = written.and_then(|_| std::env::current_exe()).and_then(|e| Command::new(e).args(["--crash", name]).spawn());
        if opened.is_err() {
            platform::message(tr("Hovirka stopped because of an internal error. Please start it again."));
        }
        std::process::exit(1);
    }));
}

impl Report {
    fn of(p: &PanicHookInfo) -> Report {
        let said = p.payload_as_str().unwrap_or_default();
        Report {
            version: env!("CARGO_PKG_VERSION").into(), // not translated
            place: p.location().map_or("?".into(), |l| format!("{}:{}", short(l.file()), l.line())),
            thread: std::thread::current().name().unwrap_or_default().into(),
            reason: harmless(said),
            calls: platform::calls(),
        }
    }

    /// As the file has it: a line for each part.
    pub fn write(&self) -> String {
        let mut lines = vec![self.version.as_str(), &self.place, &self.thread, &self.reason];
        lines.extend(self.calls.iter().map(|c| c.as_str()));
        lines.iter().map(|l| l.replace(['\r', '\n'], " ")).collect::<Vec<_>>().join("\n")
    }

    pub fn read(text: &str) -> Report {
        let mut lines = text.lines().map(str::to_string);
        let mut next = || lines.next().unwrap_or_default();
        Report { version: next(), place: next(), thread: next(), reason: next(), calls: lines.collect() }
    }

    /// The last one.
    pub fn last() -> Report {
        Report::read(&std::fs::read_to_string(path()).unwrap_or_default())
    }

    /// The report as it's shown, copied and sent, always in English. As many of the calls as an address has room for.
    pub fn text(&self, system: &str) -> String {
        let thread = if self.thread.is_empty() { String::new() } else { format!(", thread \"{}\"", self.thread) };
        // not translated:
        let mut text = format!("Hovirka {} · {system}\nWhere: {}{thread}\nWhat: {}", self.version, self.place, self.reason);

        for call in &self.calls {
            let longer = format!("{text}\n{call}");
            if self.address(&longer).len() > LONGEST {
                break;
            }
            text = longer;
        }
        text
    }

    /// The page on GitHub with the message ready. The same crash has the same title, whatever the language.
    pub fn address(&self, text: &str) -> String {
        let title = format!("Crash {}: {}", self.version, self.place.strip_prefix("src/").unwrap_or(&self.place)); // not translated
        let body = format!("**{}**\n\n\n\n```\n{text}\n```\n", tr("What were you doing before this?"));
        format!("{ISSUES}?title={}&body={}", encoded(&title), encoded(&body))
    }
}

/// For the window that tells of it: what ended, and the report.
pub struct Crash {
    pub ended: Ended,
    pub text: String,
    pub address: String,
}

impl Crash {
    pub fn new(ended: &str) -> Crash {
        let ended = match Ended::named(ended) {
            // Such a conversation is gone once the app starts again.
            Ended::Talk if settings::get().talk_keep == Keep::Session => Ended::App,
            e => e,
        };
        let report = Report::last();
        let text = report.text(&platform::system());
        Crash { ended, address: report.address(&text), text }
    }
}

/// Starts the app, which has ended.
pub fn start_again() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // By the system and not by this process, so that the permissions are the app's own.
    #[cfg(target_os = "macos")]
    if let Some(app) = exe.ancestors().nth(3).filter(|a| a.extension().is_some_and(|e| e == "app")) {
        return Command::new("/usr/bin/open").arg("-n").arg(app).spawn().map(drop).map_err(|e| e.to_string());
    }
    Command::new(exe).spawn().map(drop).map_err(|e| e.to_string())
}

/// Where a source file is, without the folders of the computer that built the app.
fn short(file: &str) -> String {
    let file = file.replace('\\', "/");
    match file.rfind("/src/") {
        Some(at) => file[file[..at].rfind('/').map_or(0, |i| i + 1)..].into(),
        None => file,
    }
}

/// An error's words up to where they could quote the user's text: at a quote, a letter that isn't English, a path, or a
/// new line.
pub fn harmless(said: &str) -> String {
    const KNOWN: [&str; 6] = ["`Option::unwrap()`", "`Result::unwrap()`", "`None`", "`Err`", "`left == right`", "`left != right`"];
    let mut end = 0;
    while let Some(c) = said[end..].chars().next() {
        if let Some(k) = KNOWN.iter().find(|k| said[end..].starts_with(*k)) {
            end += k.len();
        } else if end < 300 && (c.is_ascii_alphanumeric() || " ,.:;()_{}<>=!+-*#[]".contains(c)) {
            end += 1;
        } else {
            return format!("{}…", said[..end].trim_end());
        }
    }
    said.trim_end().into()
}

fn encoded(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The app's own functions that were being called, from the names in the program itself.
#[cfg(unix)]
pub fn named_calls() -> Vec<String> {
    let all = std::backtrace::Backtrace::force_capture().to_string();
    own(&all)
}

#[cfg(any(unix, test))]
fn own(trace: &str) -> Vec<String> {
    let names = trace.lines().filter_map(|l| {
        let (n, name) = l.trim().split_once(": ")?;
        n.parse::<u32>().ok().map(|_| name.trim_start_matches('<'))
    });
    let ours = |n: &&str| ["hovirka::", "tinyasr::"].iter().any(|o| n.starts_with(o)) && !n.starts_with("hovirka::crash::");
    names.filter(ours).map(|n| n.chars().filter(char::is_ascii).take(90).collect()).take(20).collect()
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_of_the_computer_is_in_a_place() {
        assert_eq!(short(r"src\talk\store.rs"), "src/talk/store.rs");
        assert_eq!(short("/Users/someone/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/eframe-0.38.1/src/native/run.rs"), "eframe-0.38.1/src/native/run.rs");
        assert_eq!(short(r"C:\Users\Someone\hovirka\vendor\tinyasr\src\model.rs"), "tinyasr/src/model.rs");
        assert_eq!(short("/rustc/0123/library/core/src/str/mod.rs"), "core/src/str/mod.rs");
    }

    #[test]
    fn only_our_calls_are_named() {
        let trace = "   0: std::backtrace::Backtrace::create\n   1: hovirka::crash::watch::{{closure}}\n             at /Users/someone/x.rs:3\n   2: core::panicking::panic_fmt\n   3: hovirka::talk::store::Talk::line\n   4: <tinyasr::Model as core::fmt::Debug>::fmt\n  12: main\n";
        assert_eq!(own(trace), ["hovirka::talk::store::Talk::line", "tinyasr::Model as core::fmt::Debug>::fmt"]);
    }
}
