//! What the app can do: the list at the end of the tour and on the Help tab, and the tips by the tray icon.

use crate::look::Look;
use crate::settings::Settings;
use crate::slang::SETS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
    Talks,
    HandsFree,
    Commands,
    Fillers,
    UndoKey,
    Words,
    Slang,
    Snippets,
    Rules,
    Rewrite,
    Look,
    Languages,
    Learning,
}

/// How a feature stands with this user. The windows show it beside its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// It isn't something to switch.
    Always,
    Off,
    On,
    /// So many sets of slang are on.
    Sets(usize),
    /// Rewriting has no API key yet.
    NeedsKey,
}

fn on(yes: bool) -> State {
    if yes { State::On } else { State::Off }
}

impl Feature {
    /// In the order they are shown: the first has a row of its own, and the others are two in a row.
    pub const ALL: [Feature; 13] = [
        Feature::Talks,
        Feature::HandsFree,
        Feature::Commands,
        Feature::Fillers,
        Feature::UndoKey,
        Feature::Words,
        Feature::Slang,
        Feature::Snippets,
        Feature::Rules,
        Feature::Rewrite,
        Feature::Look,
        Feature::Languages,
        Feature::Learning,
    ];

    /// Its name in the settings file, for tips that were closed.
    pub fn id(self) -> &'static str {
        match self {
            Feature::Talks => "talks",
            Feature::HandsFree => "hands-free",
            Feature::Commands => "commands",
            Feature::Fillers => "fillers",
            Feature::UndoKey => "undo-key",
            Feature::Words => "words",
            Feature::Slang => "slang",
            Feature::Snippets => "snippets",
            Feature::Rules => "rules",
            Feature::Rewrite => "rewrite",
            Feature::Look => "look",
            Feature::Languages => "languages",
            Feature::Learning => "learning",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Feature::Talks => "Conversations",
            Feature::HandsFree => "Hands-free",
            Feature::Commands => "Spoken commands",
            Feature::Fillers => "Leave out “um”",
            Feature::UndoKey => "Undo key",
            Feature::Words => "Your words",
            Feature::Slang => "Slang",
            Feature::Snippets => "Snippets",
            Feature::Rules => "App rules",
            Feature::Rewrite => "Rewrite with AI",
            Feature::Look => "Look",
            // A test counts them.
            Feature::Languages => "94 languages",
            Feature::Learning => "Learns from you",
        }
    }

    /// One short line about it.
    pub fn about(self) -> &'static str {
        match self {
            Feature::Talks => "A call in any program becomes text: who said what, and an AI summary",
            Feature::HandsFree => "Tap the key twice, then just talk",
            Feature::Commands => "“New line”, “undo that”",
            Feature::Fillers => "Hesitation isn’t typed",
            Feature::UndoKey => "One press takes the last text back",
            Feature::Words => "Names and terms, spelled your way",
            Feature::Slang => "Ready words for IT, games and more",
            Feature::Snippets => "A short phrase types a longer text",
            Feature::Rules => "No full stop in chats, and the like",
            Feature::Rewrite => "Friendlier, shorter, or in English",
            Feature::Look => "Themes, size and colours on screen",
            Feature::Languages => "Each with a key of its own",
            Feature::Learning if cfg!(target_os = "macos") => "Correct a word by the menu bar icon",
            Feature::Learning => "Correct a word by the tray icon",
        }
    }

    /// The tab of the settings it's on, as `--settings` takes it. None if it isn't there.
    pub fn tab(self) -> Option<&'static str> {
        Some(match self {
            Feature::Talks => "talks",
            Feature::HandsFree | Feature::Commands | Feature::Fillers => "dictation",
            Feature::UndoKey | Feature::Languages => "languages",
            Feature::Words | Feature::Slang | Feature::Snippets | Feature::Rules => "words",
            Feature::Rewrite => "ai",
            Feature::Look => "look",
            // It's in the panel by the tray icon.
            Feature::Learning => return None,
        })
    }

    /// The section of the settings on Windows and Linux, where the user's own text has a section for each kind. `tab`
    /// stays as it is for the tabs of the macOS window.
    pub fn section(self) -> Option<&'static str> {
        match self {
            Feature::Slang => Some("slang"),
            Feature::Snippets => Some("snippets"),
            Feature::Rules => Some("apps"),
            _ => self.tab(),
        }
    }

    /// `key`: whether an API key is saved for the chosen service, if that is known.
    pub fn state(self, s: &Settings, key: Option<bool>) -> State {
        match self {
            Feature::HandsFree => on(s.hands_free),
            Feature::Commands => on(s.commands),
            Feature::Fillers => on(s.fillers),
            // The user's own server may ask for no key.
            Feature::Rewrite if key == Some(false) && s.service != crate::cloud::Service::Server => State::NeedsKey,
            Feature::Rewrite => on(s.cloud),
            Feature::Slang => match SETS.iter().filter(|set| s.slang.is_on(set) && speaks(s, set.lang)).count() {
                0 => State::Off,
                n => State::Sets(n),
            },
            _ => State::Always,
        }
    }
}

fn speaks(s: &Settings, lang: &str) -> bool {
    s.binds.iter().any(|b| b.lang == lang)
}

/// A feature this user doesn't use yet and hasn't closed the tip about, and what to say of it.
pub fn tip(s: &Settings) -> Option<(Feature, &'static str)> {
    // Rewriting is left out: it costs money.
    let tips = [
        (Feature::HandsFree, !s.hands_free, "Tap a key twice, and talk without holding it."),
        (Feature::Slang, Feature::Slang.state(s, None) == State::Off && SETS.iter().any(|set| speaks(s, set.lang)), "Talk about code or games? Switch on a set of slang."),
        (Feature::Commands, !s.commands, "Say “new line” or “undo that”: switch on spoken commands."),
        (Feature::Snippets, s.snippets.is_empty(), "A short phrase can type a longer text, such as your address."),
        (Feature::UndoKey, s.undo_key.is_none(), "Give undoing a key: one press takes the last text back."),
        (Feature::Look, s.look == Look::FIRST, "The words on screen can look your way: themes, size and colours."),
    ];
    tips.into_iter().find(|(f, unused, _)| *unused && !s.tips.iter().any(|t| t == f.id())).map(|(f, _, text)| (f, text))
}

/// No tip about this one again.
pub fn close_tip(s: &mut Settings, f: Feature) {
    if !s.tips.iter().any(|t| t == f.id()) {
        s.tips.push(f.id().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_languages() {
        assert_eq!(Feature::Languages.name(), format!("{} languages", crate::langs::all().len()));
    }
}
