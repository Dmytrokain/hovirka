//! Where things are, and starting when the user signs in.

use std::path::PathBuf;
use std::process::Command;

use objc2_foundation::NSLocale;

use super::APP;

fn library() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library") // not translated
}

pub fn settings_dir() -> PathBuf {
    data_dir()
}

pub fn data_dir() -> PathBuf {
    library().join("Application Support").join(APP) // not translated
}

pub fn locale() -> Option<String> {
    NSLocale::preferredLanguages().firstObject().map(|l| l.to_string())
}

/// The language of macOS itself.
pub fn ui_language() -> Option<String> {
    locale()
}

pub fn curl() -> Command {
    Command::new("/usr/bin/curl")
}

const AGENT: &str = "io.github.dmytrokain.hovirka";

fn agent_file() -> PathBuf {
    library().join("LaunchAgents").join(format!("{AGENT}.plist")) // not translated
}

pub fn autostart() -> bool {
    agent_file().exists()
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let f = agent_file();
    let r = if on {
        let exe = std::env::current_exe().unwrap_or_default().display().to_string().replace('&', "&amp;").replace('<', "&lt;");
        let text = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>{AGENT}</string>\n<key>ProgramArguments</key><array><string>{exe}</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"
        );
        std::fs::create_dir_all(f.parent().unwrap()).and_then(|_| std::fs::write(f, text))
    } else {
        std::fs::remove_file(f)
    };
    r.map_err(|e| e.to_string())
}
