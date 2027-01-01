//! The Conversations section: the language of a conversation, what happens as one is recorded, and how long the texts
//! are kept.

use eframe::egui::{ComboBox, Label, RichText, Ui};

use super::*;
use crate::talk::store::Store;
use crate::tr::{fill, tr};
use crate::{clock, langs};

/// How often the saved conversations are counted again.
const COUNT_EVERY: Duration = Duration::from_secs(5);

fn keep_name(keep: Keep) -> &'static str {
    match keep {
        Keep::Always => "Until I delete them",
        Keep::Month => "30 days",
        Keep::Session => "Until Hovirka quits",
    }
}

/// The day a conversation began, from "2027-01-31 18:05", as `Store::forget` takes it.
fn day(began: &str) -> Option<i64> {
    let mut date = began.get(..10)?.split('-').map(|n| n.parse::<u16>().ok());
    let (year, month, day) = (date.next()??, date.next()??, date.next()??);
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then(|| clock::days(year.into(), month.into(), day.into()))
}

impl Window {
    pub(super) fn talks_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Conversations"));
        card(ui, |ui| {
            self.setting_row(ui, "Conversation language");
            note_below(ui, tr(if self.s.talk_lang.is_none() { "Hovirka detects it for each phrase, among your languages." } else { "The whole conversation is written down in this language." }));
            line(ui);
            self.setting_row(ui, "Remind me to tell the others");
            note_below(ui, tr("Before each recording, with a message ready for the chat."));
            line(ui);
            self.setting_row(ui, "Remove the echo");
            note_below(ui, tr("Without headphones the microphone hears the others too. Hovirka doesn’t write their words down twice."));
            line(ui);
            self.setting_row(ui, "Keep the texts");
            // Said before they are gone.
            let doomed = self.doomed();
            if doomed > 0 {
                let text = if self.s.talk_keep == Keep::Month { "Conversations older than 30 days will be deleted: {n}" } else { "Saved conversations will be deleted when Hovirka quits: {n}" };
                let text = RichText::new(fill(text, &[("n", &doomed.to_string())])).size(12.5).color(colors(ui).bad);
                ui.add(Label::new(text).wrap());
                ui.add_space(10.0);
            }
        });
        caption(ui, tr("The sound is never kept."));
    }

    /// How many saved conversations the chosen time to keep them would delete.
    fn doomed(&mut self) -> usize {
        let keep = self.s.talk_keep;
        if keep == Keep::Always {
            return 0;
        }
        if let Some((_, _, n)) = self.doomed.filter(|(k, at, _)| *k == keep && at.elapsed() < COUNT_EVERY) {
            return n;
        }
        let now = wire::now(&self.talks);
        let today = clock::now().days;
        let all = Store { folder: self.talks.clone() }.all();
        // The one being recorded stays.
        let saved = all.iter().filter(|t| !(now.recording && t.id == now.id));
        let n = saved.filter(|t| keep == Keep::Session || day(&t.began).is_some_and(|d| today - d > 30)).count();
        self.doomed = Some((keep, Instant::now(), n));
        n
    }

    /// Automatically, or one of the languages that have keys.
    pub(super) fn talk_lang_choice(&mut self, ui: &mut Ui) {
        let name = |code: &str| tr(langs::name(code).unwrap_or("?"));
        let auto = tr("Detect automatically");
        // One that was since removed from the languages is still shown by its name.
        let chosen = self.s.talk_lang.as_deref().map_or(auto, name);
        ComboBox::from_id_salt("talk language").width(220.0).truncate().selected_text(chosen).show_ui(ui, |ui| {
            compact(ui);
            ui.selectable_value(&mut self.s.talk_lang, None, auto);
            // Two keys may be for one language.
            for (i, b) in self.s.binds.iter().enumerate() {
                if !self.s.binds[..i].iter().any(|a| a.lang == b.lang) {
                    ui.selectable_value(&mut self.s.talk_lang, Some(b.lang.clone()), name(&b.lang));
                }
            }
        });
    }

    pub(super) fn talk_keep_choice(&mut self, ui: &mut Ui) {
        ComboBox::from_id_salt("keep texts").width(220.0).selected_text(tr(keep_name(self.s.talk_keep))).show_ui(ui, |ui| {
            compact(ui);
            for keep in Keep::ALL {
                ui.selectable_value(&mut self.s.talk_keep, keep, tr(keep_name(keep)));
            }
        });
    }
}
