//! Hold-to-talk dictation: hold a key, speak, release, and the text is typed at the cursor.
#![windows_subsystem = "windows"]

#[cfg(test)]
mod accept;
mod api_key;
mod audio;
mod cli;
mod clock;
mod cloud;
mod controller;
mod crash;
#[cfg(not(target_os = "macos"))]
mod crash_window;
mod demo;
mod features;
mod hear;
mod icon;
mod keys;
mod label;
mod langs;
mod learn;
mod look;
mod meter;
mod models;
mod platform;
mod presence;
mod recent;
mod recog;
mod settings;
mod settings_window;
mod slang;
mod sounds;
mod talk;
#[cfg(not(target_os = "macos"))]
mod talk_window;
mod text;
mod tour_window;
mod tr;
mod undo;
mod words;

fn main() {
    let first_run = !settings::load();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        if cli::is_window(&args[0]) {
            crash::watch(true);
        }
        if let Err(e) = cli::run(&args) {
            println!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    crash::watch(false);
    if first_run {
        _ = settings::set(settings::get()); // so that the settings open by themselves only once
    }
    if let Err(e) = platform::run(first_run) {
        platform::message(&e);
        std::process::exit(1);
    }
}
