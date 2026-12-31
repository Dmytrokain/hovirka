//! What the app can do: the list at the end of the tour and on the Help tab, and the tips by the tray icon.

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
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

impl Feature {
    /// In the order they are shown, two in a row.
    pub const ALL: [Feature; 12] = [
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
        todo!()
    }

    pub fn name(self) -> &'static str {
        todo!()
    }

    /// One short line about it.
    pub fn about(self) -> &'static str {
        todo!()
    }

    /// The tab of the settings it's on, as `--settings` takes it. None if it isn't there.
    pub fn tab(self) -> Option<&'static str> {
        todo!()
    }

    /// `key`: whether an API key is saved for the chosen service, if that is known.
    pub fn state(self, _s: &Settings, _key: Option<bool>) -> State {
        todo!()
    }
}

/// A feature this user doesn't use yet and hasn't closed the tip about, and what to say of it.
pub fn tip(_s: &Settings) -> Option<(Feature, &'static str)> {
    todo!()
}

/// No tip about this one again.
pub fn close_tip(_s: &mut Settings, _f: Feature) {
    todo!()
}
