//! What is different in some programs. An entry is a program and its rules: "telegram = no-period, lowercase".
//!
//! - `no-period`: no full stop at the end.
//! - `lowercase`: no capital at the start.
//! - `no-breaks`: spaces instead of line breaks.

/// The rules in the order the windows show them.
pub const RULES: [&str; 3] = ["no-period", "lowercase", "no-breaks"];

/// Each program of the entries once, as the user wrote it first, and which of `RULES` it has.
pub fn list(entries: &[String]) -> Vec<(String, [bool; 3])> {
    let mut found: Vec<(String, [bool; 3])> = Vec::new();
    for (name, rules) in entries.iter().filter_map(|e| parse(e)) {
        let at = found.iter().position(|(first, _)| program(first) == program(name)).unwrap_or_else(|| {
            found.push((name.to_string(), [false; 3]));
            found.len() - 1
        });
        for rule in rules {
            if let Some(i) = RULES.iter().position(|r| r.eq_ignore_ascii_case(rule)) {
                found[at].1[i] = true;
            }
        }
    }
    found
}

/// Switches one of `RULES` for a program. Adds the program if it isn't there.
pub fn switch(entries: &mut Vec<String>, app: &str, rule: usize, on: bool) {
    add(entries, app);
    let (app, rule) = (program(app), RULES[rule]);
    let is = |r: &str| r.eq_ignore_ascii_case(rule);
    let mut has = entries.iter().filter_map(|e| parse(e)).any(|(name, mut rules)| program(name) == app && rules.any(is));
    // A program can have more than one entry. Only those that change are written anew, with all their other words.
    for e in entries.iter_mut() {
        let Some((name, rules)) = parse(e).filter(|(name, _)| program(name) == app) else { continue };
        let mut rules: Vec<&str> = rules.filter(|r| !r.is_empty()).collect();
        if on && !has {
            rules.push(rule);
            has = true;
        } else if !on && rules.iter().any(|r| is(r)) {
            rules.retain(|r| !is(r));
        } else {
            continue;
        }
        *e = format!("{name} = {}", rules.join(", ")).trim_end().to_string();
    }
}

/// Adds a program, with no rules yet. False if it's there already, or can't be a name.
pub fn add(entries: &mut Vec<String>, app: &str) -> bool {
    let (name, key) = (app.trim(), program(app));
    // The first "=" ends the name, and an entry is one line of the settings.
    let can = !key.is_empty() && !name.contains(['=', '\n', '\r']);
    let new = can && !entries.iter().filter_map(|e| parse(e)).any(|(other, _)| program(other) == key);
    if new {
        entries.push(format!("{name} ="));
    }
    new
}

/// Forgets a program.
pub fn remove(entries: &mut Vec<String>, app: &str) {
    let app = program(app);
    entries.retain(|e| parse(e).is_none_or(|(name, _)| program(name) != app));
}

/// `entries` are applied if they name `app`; what can't be understood in them is skipped.
pub fn apply(text: &str, app: Option<&str>, entries: &[String]) -> String {
    let Some(app) = app.map(program) else { return text.to_string() };
    let rules: Vec<&str> = entries
        .iter()
        .filter_map(|e| parse(e))
        .filter(|(name, _)| program(name) == app)
        .flat_map(|(_, rules)| rules)
        .collect();
    let has = |rule: &str| rules.iter().any(|r| r.eq_ignore_ascii_case(rule));

    let mut t = text.to_string();
    if has("no-breaks") {
        t = one_line(&t);
    }
    if has("no-period") {
        remove_period(&mut t);
    }
    if has("lowercase") {
        lowercase(&mut t);
    }
    t
}

fn one_line(t: &str) -> String {
    if !t.contains('\n') {
        return t.to_string();
    }
    t.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A service's answer as it can be typed into `app`. In a terminal a line break runs what was typed, and nobody has read
/// the answer yet, so there it's one line.
pub fn safe(answer: &str, app: Option<&str>) -> String {
    if app.is_some_and(is_terminal) { one_line(answer) } else { answer.to_string() }
}

/// Programs for command lines whose names don't say "terminal", as `platform::active_app` names them on each system.
const TERMINALS: [&str; 42] = [
    "cmd", "powershell", "pwsh", "conhost", "openconsole", "conemu", "conemu64", "mintty", "putty", "kitty", "mobaxterm", "wsl", "bash", "ubuntu",
    "iterm", "iterm2", "warp", "ghostty", "alacritty", "wezterm", "wezterm-gui", "hyper", "tabby", "rio", "termius", "konsole", "xterm", "uxterm",
    "urxvt", "st", "st-256color", "foot", "terminator", "terminology", "tilix", "guake", "yakuake", "kgx", "console", "ptyxis", "cool-retro-term", "contour",
];

fn is_terminal(app: &str) -> bool {
    let name = program(app);
    // Linux programs may be called "org.wezfurlong.wezterm". The Mac's own is named in the language of the system.
    let last = name.rsplit('.').next().unwrap_or(&name);
    ["terminal", "термінал", "терминал", "终端", "終端機", "ターミナル", "터미널"].iter().any(|t| name.contains(t)) || TERMINALS.contains(&last)
}

/// An entry's program, as written, and the words for its rules. None if it names no program.
fn parse(entry: &str) -> Option<(&str, impl Iterator<Item = &str>)> {
    let (name, rules) = entry.split_once('=')?;
    let name = name.trim();
    (!program(name).is_empty()).then(|| (name, rules.split(',').map(str::trim)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_one_line_only_in_terminals() {
        for app in ["WindowsTerminal.exe", "cmd", "Terminal", "Термінал", "iTerm2", "Gnome-terminal", "org.wezfurlong.wezterm", "com.mitchellh.ghostty", "XTerm"] {
            assert_eq!(safe("ls\n\n  rm x", Some(app)), "ls rm x", "{app}");
        }
        for app in [Some("Telegram"), Some("Steam"), Some("Code"), None] {
            assert_eq!(safe("ls\nrm x", app), "ls\nrm x");
        }
    }
}
