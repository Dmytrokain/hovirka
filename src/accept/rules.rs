use crate::text::rules::apply;

fn applied(text: &str, app: &str, entry: &str) -> String {
    apply(text, Some(app), &[entry.to_string()])
}

#[test]
#[ignore = "1.1"]
fn no_period() {
    assert_eq!(applied("Добре. Буду о п'ятій.", "Telegram", "telegram = no-period"), "Добре. Буду о п'ятій");
    for t in ["Справді?", "Так!", "Ну...", "Ну…"] {
        assert_eq!(applied(t, "Telegram", "telegram = no-period"), t);
    }
}

#[test]
#[ignore = "1.1"]
fn lowercase() {
    assert_eq!(applied("Git status.", "WindowsTerminal", "WindowsTerminal = no-period, lowercase"), "git status");
    // Names keep their capitals.
    assert_eq!(applied("GitHub is down", "x", "x = lowercase"), "GitHub is down");
    assert_eq!(applied("API works", "x", "x = lowercase"), "API works");
}

#[test]
#[ignore = "1.1"]
fn no_breaks() {
    assert_eq!(applied("a\n\nb\nc", "x", "x = no-breaks"), "a b c");
}

#[test]
#[ignore = "1.1"]
fn only_in_that_program() {
    assert_eq!(applied("Так.", "Word", "telegram = no-period"), "Так.");
    assert_eq!(applied("Так.", "Telegram", "telegram.exe = no-period"), "Так");
    assert_eq!(apply("Так.", None, &["telegram = no-period".into()]), "Так.");
    for broken in ["", "=", "telegram =", "telegram = nonsense", "= no-period"] {
        assert_eq!(applied("Так.", "telegram", broken), "Так.");
    }
}

/// The name of a program as rules have it: its file's, without the folder and ".exe".
#[cfg(windows)]
#[test]
#[ignore = "1.1"]
fn names_a_program() {
    let us = std::env::current_exe().unwrap().file_stem().unwrap().to_str().unwrap().to_string();
    assert_eq!(crate::platform::app_of(std::process::id()), Some(us));
    assert_eq!(crate::platform::app_of(0), None);
}
