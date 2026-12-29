//! Hold-to-talk dictation for Windows: hold a key, speak, release, and the text is typed at the cursor.
//!
//! Three threads: this one has the windows and the keyboard hook (`app`), one has the microphone (`audio`), and one
//! recognizes speech and types the text (`recog`).
#![windows_subsystem = "windows"]

mod app;
mod audio;
mod cli;
mod keys;
mod overlay;
mod recog;
mod settings;
mod settings_window;
mod tray;
mod typing;
mod win;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        if let Err(e) = cli::run(&args) {
            println!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    // Without this, a failure in one thread would leave the icon in the tray and dictation silently dead.
    std::panic::set_hook(Box::new(|p| {
        win::message(&format!("TinyASR Dictate stopped because of an internal error. Please start it again.\n\n{p}"));
        std::process::exit(1);
    }));
    if let Err(e) = app::run() {
        win::message(&e);
        std::process::exit(1);
    }
}
