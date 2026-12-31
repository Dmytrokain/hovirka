//! The Words tab: the user's words, the slang, snippets and rules for programs, each a list with an entry in a line.

use eframe::egui::Ui;

use super::*;
use crate::words;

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
    pub(super) fn words_tab(&mut self, ui: &mut Ui) {
        if let Some(set) = self.slang.open {
            return self.slang_set(ui, set);
        }
        section(ui, "Your words");
        if list_box(ui, WORDS, &mut self.words, "GitHub\nгітхаб = GitHub") {
            self.s.words = words::lines(&self.words);
        }
        caption(ui, "Names and terms to listen for, one per line. Or how it sounds = how to write it.");

        self.slang(ui);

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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_become_settings() {
        let ctx = eframe::egui::Context::default();
        style(&ctx);
        // The panel's mode doesn't look for microphones.
        let mut w = Window::new(Mode::Panel);
        let enter = |pressed| eframe::egui::Event::Key { key: eframe::egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let text = |t: &str| eframe::egui::Event::Text(t.into());
        for events in [vec![], vec![text("Hovirka")], vec![enter(true), enter(false)], vec![enter(true), enter(false)], vec![text("гітхаб = GitHub")]] {
            ctx.memory_mut(|m| m.request_focus(eframe::egui::Id::unique(WORDS)));
            _ = ctx.run_ui(eframe::egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.words_tab(ui));
        }
        assert_eq!(w.words, "Hovirka\n\nгітхаб = GitHub"); // the empty line stays while typing
        assert_eq!(w.s.words, ["Hovirka", "гітхаб = GitHub"]);
    }
}
