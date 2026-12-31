//! What is different in some programs. An entry is a program and its rules: "telegram = no-period, lowercase".
//!
//! - `no-period`: no full stop at the end.
//! - `lowercase`: no capital at the start.
//! - `no-breaks`: spaces instead of line breaks.

/// The rules in the order the windows show them.
#[allow(dead_code)] // until the windows use it
pub const RULES: [&str; 3] = ["no-period", "lowercase", "no-breaks"];

/// Each program of the entries once, as the user wrote it first, and which of `RULES` it has.
#[allow(dead_code)]
pub fn list(_entries: &[String]) -> Vec<(String, [bool; 3])> {
    todo!()
}

/// Switches one of `RULES` for a program. Adds the program if it isn't there.
#[allow(dead_code)]
pub fn switch(_entries: &mut Vec<String>, _app: &str, _rule: usize, _on: bool) {
    todo!()
}

/// Adds a program, with no rules yet. False if it's there already, or can't be a name.
#[allow(dead_code)]
pub fn add(_entries: &mut Vec<String>, _app: &str) -> bool {
    todo!()
}

/// Forgets a program.
#[allow(dead_code)]
pub fn remove(_entries: &mut Vec<String>, _app: &str) {
    todo!()
}

/// `entries` are applied if they name `app`; what can't be understood in them is skipped.
pub fn apply(text: &str, app: Option<&str>, entries: &[String]) -> String {
    let Some(app) = app.map(program) else { return text.to_string() };
    let rules: Vec<&str> = entries
        .iter()
        .filter_map(|e| e.split_once('='))
        .filter(|(name, _)| program(name) == app)
        .flat_map(|(_, rules)| rules.split(',').map(str::trim))
        .collect();
    let has = |rule: &str| rules.iter().any(|r| r.eq_ignore_ascii_case(rule));

    let mut t = text.to_string();
    if has("no-breaks") && t.contains('\n') {
        t = t.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    }
    if has("no-period") {
        remove_period(&mut t);
    }
    if has("lowercase") {
        lowercase(&mut t);
    }
    t
}

/// A program's name as it's compared: "Telegram.exe" is "telegram".
fn program(name: &str) -> String {
    let n = name.trim().to_lowercase();
    n.strip_suffix(".exe").unwrap_or(&n).to_string()
}

/// Only a full stop: an ellipsis says something.
fn remove_period(t: &mut String) {
    let end = t.trim_end().len();
    if t[..end].ends_with('.') && !t[..end].ends_with("..") {
        t.remove(end - 1);
    }
}

/// The first letter, unless the word is written with a capital anyway: "API", "GitHub", the English "I".
fn lowercase(t: &mut String) {
    let Some((at, first)) = t.char_indices().find(|(_, c)| c.is_alphanumeric()) else { return };
    let word = t[at..].split_whitespace().next().unwrap_or_default();
    let i = first == 'I' && !word[1..].starts_with(char::is_alphabetic);
    if !first.is_uppercase() || i || word.chars().skip(1).any(char::is_uppercase) {
        return;
    }
    t.replace_range(at..at + first.len_utf8(), &first.to_lowercase().to_string());
}
