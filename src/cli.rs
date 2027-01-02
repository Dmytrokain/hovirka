//! Command line: the windows of the app, which it starts itself, and `--quit`, which closes the running app (the installer uses it).
//! The checks that run without the hotkeys are only in builds with `--features checks`: on a Mac, another program could
//! otherwise type and listen through them with this app's permissions. On Windows, pipe the output to see it.

use crate::{langs, platform, settings_window};

#[cfg(feature = "checks")]
mod checks;

/// Whether this opens one of the app's windows, and not the one that tells of a crash.
pub fn is_window(arg: &str) -> bool {
    ["--settings", "--setup", "--panel", "--tour", "--news", "--talks"].contains(&arg)
}

pub fn run(args: &[String]) -> Result<(), String> {
    #[cfg(feature = "checks")]
    if let Some(done) = checks::run(args) {
        return done;
    }
    match args[0].as_str() {
        "--settings" => settings_window::run_settings(args.get(1).map_or("", |a| a.as_str())),
        "--setup" => settings_window::run(settings_window::Mode::Setup),
        "--panel" => settings_window::run(settings_window::Mode::Panel),
        "--tour" => settings_window::run_tour(args.get(1).map_or("", |a| a.as_str())),
        "--news" => settings_window::run(settings_window::Mode::News),
        #[cfg(not(target_os = "macos"))]
        "--talks" => crate::talk_window::run(),
        // After a crash, by itself: see `crash`.
        #[cfg(not(target_os = "macos"))]
        "--crash" => crate::crash_window::run(args.get(1).map_or("", |a| a.as_str())),
        #[cfg(target_os = "macos")]
        "--crash" => platform::show_crash(args.get(1).map_or("", |a| a.as_str())),
        "--languages" => {
            langs::all().iter().for_each(|(code, name)| println!("{code}\t{name}"));
            Ok(())
        }
        "--quit" => {
            platform::quit_running();
            Ok(())
        }
        #[cfg(not(target_os = "macos"))]
        "--label" => {
            crate::label::start(platform::label);
            crate::label::demo(args.get(1).map_or("Оскільки на день можна було здобути лише вісімнадцять медалей, низка країн не змогла піднятися на п'єдестал. Але кожна з них усе одно привезла додому щось важливе, і про це варто розповісти окремо, бо такі історії запам'ятовуються надовше за цифри.", |t| t));
            Ok(())
        }
        _ => Err("usage: --settings [TAB[:SET]] | --setup | --panel | --tour [all] | --news | --languages | --label [TEXT] | --quit".into()),
    }
}
