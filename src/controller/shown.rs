//! What the label on screen shows of a dictation, and until when.

use std::ops::Range;
use std::time::{Duration, Instant};

use crate::keys::Bind;
use crate::label::{self, Mood};
use crate::tr::{fill, tr};
use crate::{cloud, langs};

pub(super) const NOTICE_FOR: Duration = Duration::from_secs(5);

/// The language as shown beside the wave: its first part, in capitals.
pub fn tag(lang: &str) -> String {
    lang.split('-').next().unwrap_or(lang).to_uppercase()
}

/// The key held for this language, as short as it can be said.
pub fn key_tag(binds: &[Bind], lang: &str) -> String {
    let Some(b) = binds.iter().find(|b| b.lang == lang) else { return String::new() };
    let name = b.key.name();
    if b.key.with != 0 {
        return name; // all of a combination has to be said
    }
    // not translated: names of keys
    let short = if cfg!(target_os = "macos") {
        [("Option", "⌥"), ("Command", "⌘"), ("Control", "⌃")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    } else {
        [("Alt", "Alt"), ("Ctrl", "Ctrl"), ("Menu", "Menu")].iter().find(|(n, _)| name.contains(n)).map(|(_, k)| *k)
    };
    short.map_or(name, String::from)
}

/// The label on screen, and when to change it.
#[derive(Default)]
pub(super) struct Label {
    /// The language being heard, and since when.
    pub(super) listening: Option<(String, Instant)>,
    pub(super) live: String,
    /// The parts of `live` that will be followed, not typed.
    pub(super) marks: Vec<Range<usize>>,
    pub(super) visible: bool,
    pub(super) show_after: Duration,
    pub(super) hide_at: Option<Instant>,
    /// Who is rewriting a text now.
    pub(super) rewriting: Option<cloud::Service>,
    /// Why it failed, to be told once nobody is dictating.
    pub(super) failed: Option<String>,
}

impl Label {
    pub(super) fn show(&mut self, mood: Mood, text: &str) {
        self.visible = true;
        self.hide_at = None;
        label::show(mood, text);
    }

    pub(super) fn hide(&mut self) {
        self.visible = false;
        self.hide_at = None;
        label::hide();
    }

    /// Shows what is left to show when there is nothing of the dictation anymore.
    pub(super) fn rest(&mut self) {
        if self.listening.is_some() {
            return self.hide();
        }
        if let Some(why) = self.failed.take() {
            label::tags("", "");
            self.show(Mood::Problem, &why);
            self.hide_at = Some(Instant::now() + NOTICE_FOR);
        } else if let Some(service) = self.rewriting {
            label::tags("", "");
            self.show(Mood::Working, tr(service.working()));
        } else {
            self.hide();
        }
    }

    pub(super) fn show_listening(&mut self) {
        if let Some((lang, _)) = &self.listening {
            if self.live.is_empty() {
                self.show(Mood::Listening, &fill("Listening · {language}", &[("language", langs::name(lang).map_or("?", |n| tr(n)))]));
            } else {
                self.visible = true;
                self.hide_at = None;
                label::show_live(&self.live, self.marks.clone());
            }
        }
    }
}
