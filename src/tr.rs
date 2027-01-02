//! The language of the app's own windows and messages: English, as in the code, or Ukrainian, from the tables in
//! `res/ui/uk`. A table has the English text and the Ukrainian one in each line, with a tab between them, and "\n" for a
//! line break. What isn't in the tables stays in English.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ui {
    English,
    Ukrainian,
}

impl Ui {
    pub const ALL: [(Ui, &str); 2] = [(Ui::English, "en"), (Ui::Ukrainian, "uk")];

    /// What the user chose, or else what the system speaks.
    pub fn choose(chosen: Option<Ui>, system: Option<&str>) -> Ui {
        let uk = |l: &str| l.to_lowercase().split(['-', '_', '.', '@']).next() == Some("uk");
        chosen.unwrap_or(if system.is_some_and(uk) { Ui::Ukrainian } else { Ui::English })
    }

    pub fn named(code: &str) -> Option<Ui> {
        Ui::ALL.iter().find(|u| u.1 == code).map(|u| u.0)
    }

    pub fn code(self) -> &'static str {
        Ui::ALL[self as usize].1
    }
}

/// One table for each part of the app, so that they can be written apart.
const TABLES: [&str; 14] = [
    include_str!("../res/ui/uk/core.tsv"),
    include_str!("../res/ui/uk/guide.tsv"),
    include_str!("../res/ui/uk/windows.tsv"),
    include_str!("../res/ui/uk/tabs.tsv"),
    include_str!("../res/ui/uk/mac.tsv"),
    include_str!("../res/ui/uk/presence.tsv"),
    include_str!("../res/ui/uk/names.tsv"),
    include_str!("../res/ui/uk/news.tsv"),
    include_str!("../res/ui/uk/pages.tsv"),
    include_str!("../res/ui/uk/sides.tsv"),
    include_str!("../res/ui/uk/talk.tsv"),
    include_str!("../res/ui/uk/sound.tsv"),
    include_str!("../res/ui/uk/sum.tsv"),
    include_str!("../res/ui/uk/crash.tsv"),
];

/// Each English text and its translation.
pub fn entries() -> impl Iterator<Item = (String, String)> {
    let line = |s: &str| s.replace("\\n", "\n");
    TABLES.iter().flat_map(|t| t.lines()).filter_map(|l| l.split_once('\t')).map(move |(en, uk)| (line(en), line(uk)))
}

static NOW: AtomicU8 = AtomicU8::new(Ui::English as u8);

#[cfg(test)]
thread_local! {
    /// The tests run side by side, each with its own language.
    static IN_TEST: std::cell::Cell<Ui> = const { std::cell::Cell::new(Ui::English) };
}

/// The language from now on.
pub fn set(ui: Ui) {
    #[cfg(test)]
    IN_TEST.set(ui);
    NOW.store(ui as u8, Relaxed);
}

pub fn now() -> Ui {
    #[cfg(test)]
    return IN_TEST.get();
    #[cfg(not(test))]
    if NOW.load(Relaxed) == Ui::Ukrainian as u8 { Ui::Ukrainian } else { Ui::English }
}

/// A text of the app in the language of now.
pub fn tr(text: &str) -> &str {
    static UK: OnceLock<HashMap<String, String>> = OnceLock::new();
    match now() {
        Ui::English => text,
        Ui::Ukrainian => UK.get_or_init(|| entries().collect()).get(text).map_or(text, |t| t),
    }
}

/// The same for a text with places to fill: fill("Hold {key} to speak", &[("key", "F1")]).
pub fn fill(text: &str, with: &[(&str, &str)]) -> String {
    let mut rest = tr(text);
    let mut out = String::with_capacity(rest.len() + 16);
    // In one pass, so that braces in what is filled in mean nothing.
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match with.iter().find_map(|(name, value)| Some((value, rest[1..].strip_prefix(name)?.strip_prefix('}')?))) {
            Some((value, after)) => {
                out.push_str(value);
                rest = after;
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}
