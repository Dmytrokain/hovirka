//! The settings' page.

use eframe::egui::{Align, Layout, Ui};

use super::*;
use crate::langs::Model;
use crate::{models, platform, words};

/// The box for the user's own words.
const WORDS: &str = "own words";
const SNIPPETS_EXAMPLE: &str = "my signature = Best regards,\\nOlena";
/// Programs go by another name on each system.
const RULES_EXAMPLE: &str = if cfg!(windows) {
    "telegram = no-period, lowercase"
} else if cfg!(target_os = "macos") {
    "Telegram = no-period, lowercase"
} else {
    "TelegramDesktop = no-period, lowercase"
};

impl Window {
    // ---- The settings ----

    pub(super) fn settings(&mut self, ui: &mut Ui) {
        section(ui, "Languages");
        self.languages(ui);
        caption(ui, "Hold the key, speak, release. The words are typed at the cursor.");

        section(ui, "Dictation");
        card(ui, |ui| {
            option_row(ui, &mut self.s.hands_free, "Hands-free", "Tap a language's key twice quickly, then speak without holding it. Press it once more to finish.");
            line(ui);
            option_row(ui, &mut self.s.commands, "Spoken commands", "Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French.");
            line(ui);
            option_row(ui, &mut self.s.fillers, "Leave out \"um\"", "Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\".");
            line(ui);
            self.undo_box(ui);
        });

        section(ui, "Your words");
        if list_box(ui, WORDS, &mut self.words, "GitHub\nгітхаб = GitHub") {
            self.s.words = words::lines(&self.words);
        }
        caption(ui, "Names and terms to listen for, one per line. Or how it sounds = how to write it.");

        section(ui, "Snippets");
        if list_box(ui, "snippets", &mut self.snippets, SNIPPETS_EXAMPLE) {
            self.s.snippets = words::lines(&self.snippets);
        }
        caption(ui, &format!("Say the phrase, and the longer text is typed. \\n starts a new line:\n{SNIPPETS_EXAMPLE}"));

        section(ui, "App rules");
        if list_box(ui, "rules", &mut self.rules, RULES_EXAMPLE) {
            self.s.rules = words::lines(&self.rules);
        }
        caption(ui, &format!("How to type in one program, by its name: {RULES_EXAMPLE}. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks)."));

        self.rewriting(ui);

        section(ui, "Options");
        card(ui, |ui| {
            self.microphone(ui);
            line(ui);
            switch_row(ui, &mut self.s.live, "Show live words while speaking");
            line(ui);
            let mut on = self.autostart;
            if switch_row(ui, &mut on, "Start when you sign in") {
                match platform::set_autostart(on) {
                    Ok(()) => self.autostart = on,
                    Err(e) => self.problem = Some(format!("Can't change the startup setting: {e}")),
                }
            }
        });

        if !self.permissions.is_empty() {
            section(ui, "Permissions");
            self.permission_rows(ui);
        }

        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() {
            section(ui, "Storage");
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label("Languages you no longer use");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(format!("Delete {} download{}", unused.len(), if unused.len() == 1 { "" } else { "s" })).clicked() {
                            for m in unused {
                                if let Err(e) = models::delete(m) {
                                    self.problem = Some(format!("Can't delete a model: {e}"));
                                }
                            }
                        }
                    });
                });
            });
        }
        self.help(ui);
        if let Some(p) = &self.problem {
            ui.colored_label(colors(ui).bad, p);
        }
        ui.add_space(10.0);
        ui.vertical_centered(|ui| quiet(ui, "Changes are saved right away. Your voice never leaves this computer."));
        ui.vertical_centered(|ui| quiet(ui, concat!("Hovirka ", env!("CARGO_PKG_VERSION"))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_become_settings() {
        let ctx = egui::Context::default();
        style(&ctx);
        // The panel's mode doesn't look for microphones.
        let mut w = Window::new(Mode::Panel);
        let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let text = |t: &str| egui::Event::Text(t.into());
        for events in [vec![], vec![text("Hovirka")], vec![enter(true), enter(false)], vec![enter(true), enter(false)], vec![text("гітхаб = GitHub")]] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(WORDS)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.settings(ui));
        }
        assert_eq!(w.words, "Hovirka\n\nгітхаб = GitHub"); // the empty line stays while typing
        assert_eq!(w.s.words, ["Hovirka", "гітхаб = GitHub"]);
    }

}
