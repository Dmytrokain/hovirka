//! The sections of the user's own text: their words, a list with an entry in a line; the slang; and the snippets and rules
//! for programs, each entry a row with its buttons.

use std::sync::Arc;

use eframe::egui::{self, Align, Color32, Event, FontId, Key, KeyboardShortcut, Layout, Modifiers, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, vec2};

use super::*;
use crate::text::{rules, snippets};
use crate::tr::{fill, tr};
use crate::words;

/// The box for the user's own words, and those for a new snippet and program.
const WORDS: &str = "own words";
const SAY: &str = "snippet phrase";
const TEXT: &str = "snippet text";
const APP: &str = "program name";
/// Programs go by another name on each system.
// not translated:
const PROGRAM: &str = if cfg!(windows) {
    "telegram"
} else if cfg!(target_os = "macos") {
    "Telegram"
} else {
    "TelegramDesktop"
};

/// Adds a word, and how it sounds if that is given. False if there is nothing to add, or it is there already.
#[allow(dead_code)]
pub fn add_word(_words: &mut Vec<String>, _word: &str, _sounds: &str) -> bool {
    todo!()
}

/// The word of an entry, and how it sounds.
#[allow(dead_code)]
pub fn word_parts(_entry: &str) -> (String, Option<String>) {
    todo!()
}

impl Window {
    pub(super) fn words_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Your words"));
        let example = "GitHub\nгітхаб = GitHub"; // not translated
        if list_box(ui, WORDS, &mut self.words, example) {
            self.s.words = words::lines(&self.words);
        }
        caption(ui, tr("Names and terms to listen for, one per line. Or how it sounds = how to write it."));
    }

    pub(super) fn slang_tab(&mut self, ui: &mut Ui) {
        if let Some(set) = self.slang.open {
            return self.slang_set(ui, set);
        }
        if self.s.binds.iter().any(|b| SETS.iter().any(|s| s.lang == b.lang)) {
            self.slang(ui);
        } else {
            section(ui, tr("Slang"));
            caption(ui, tr("There are no ready sets for your languages yet."));
        }
    }

    pub(super) fn snippet_rows(&mut self, ui: &mut Ui) {
        section(ui, tr("Snippets"));
        let mut gone = None;
        card(ui, |ui| {
            // What can't be read isn't shown, and stays in the settings as it is.
            for (i, (say, text)) in self.s.snippets.iter().enumerate().filter_map(|(i, e)| Some((i, snippets::pair(e)?))) {
                if snippet_row(ui, &say, &text) {
                    gone = Some(i);
                }
                line(ui);
            }
            self.new_snippet_row(ui);
        });
        if let Some(i) = gone {
            self.s.snippets.remove(i);
        }
        caption(ui, tr("Say the phrase, and the longer text is typed."));
    }

    /// Enter in either box adds; Shift and Enter start a new line in the text.
    fn new_snippet_row(&mut self, ui: &mut Ui) {
        let (say, text) = &mut self.new_snippet;
        let mut add = false;
        let (say_id, text_id) = (egui::Id::unique(SAY), egui::Id::unique(TEXT));
        ui.add_space(10.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let r = ui.add(field(say, tr("When I say"), 122.0).id(say_id));
            if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                add = true;
                if text.trim().is_empty() {
                    ui.memory_mut(|m| m.request_focus(text_id));
                }
            }
            let button = button_width(ui, tr("Add"));
            let width = ui.available_width() - button - 10.0;
            ui.allocate_ui_with_layout(vec2(width, 32.0), Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().id_salt(TEXT).max_height(100.0).show(ui, |ui| {
                    let edit = egui::TextEdit::multiline(text)
                        .id(text_id)
                        .desired_rows(1)
                        .desired_width(width)
                        .margin(egui::Margin::symmetric(10, 7))
                        .hint_text(tr("type this"))
                        .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
                    let r = ui.add(edit);
                    let enter = |e: &Event| matches!(e, Event::Key { key: Key::Enter, pressed: true, modifiers, .. } if !modifiers.shift);
                    add |= r.has_focus() && ui.input(|i| i.events.iter().any(enter));
                });
            });
            let can = snippets::entry(say, text).is_some();
            add |= ui.add_enabled(can, egui::Button::new(tr("Add")).min_size(vec2(button, 32.0))).clicked();
        });
        ui.add_space(6.0);
        if add && let Some(entry) = snippets::entry(say, text) {
            self.s.snippets.push(entry);
            say.clear();
            text.clear();
            ui.memory_mut(|m| m.request_focus(say_id));
        }
    }

    pub(super) fn rule_rows(&mut self, ui: &mut Ui) {
        section(ui, tr("App rules"));
        card(ui, |ui| {
            for (name, on) in rules::list(&self.s.rules) {
                self.rule_row(ui, &name, on);
                line(ui);
            }
            self.new_app_row(ui);
        });
        caption(ui, tr("How to type in one program. Nothing changes in the others."));
    }

    /// A program with a button for each rule, and one to forget it.
    fn rule_row(&mut self, ui: &mut Ui, name: &str, on: [bool; 3]) {
        let c = colors(ui);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
        let labels = [tr("No full stop"), tr("No capital"), tr("In one line")];
        let texts: Vec<Arc<egui::Galley>> = (labels.iter().zip(on))
            .map(|(label, on)| {
                let font = if on { FontId::new(12.5, bold()) } else { FontId::proportional(12.5) };
                ui.painter().layout_no_wrap(label.to_string(), font, if on { Color32::WHITE } else { c.quiet })
            })
            .collect();
        let pills: f32 = texts.iter().map(|t| t.size().x + 22.0 + 6.0).sum();
        let mut left = rect.right() - 28.0 - pills;
        let title = galley(ui, name, FontId::new(14.0, bold()), c.text, left - rect.left() - 8.0, 1);
        ui.painter().galley(pos2(rect.left(), rect.center().y - title.size().y / 2.0), title, c.text);
        for (i, text) in texts.into_iter().enumerate() {
            let pill = egui::Rect::from_min_size(pos2(left, rect.center().y - 14.0), vec2(text.size().x + 22.0, 28.0));
            left = pill.right() + 6.0;
            let r = ui.interact(pill, egui::Id::unique(("rule", name, i)), Sense::click());
            let fill = if on[i] { accent(ui) } else if r.hovered() { c.hover } else { Color32::TRANSPARENT };
            ui.painter().rect(pill, 14.0, fill, Stroke::new(1.0, if on[i] { accent(ui) } else { c.line }), StrokeKind::Inside);
            ui.painter().galley(pill.center() - text.size() / 2.0, text, c.text);
            if r.has_focus() {
                ui.painter().rect_stroke(pill.expand(2.0), 16.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on[i], format!("{name}: {}", labels[i])));
            if r.clicked() {
                rules::switch(&mut self.s.rules, name, i, !on[i]);
            }
        }
        if remove_button(ui, rect) {
            rules::remove(&mut self.s.rules, name);
        }
    }

    fn new_app_row(&mut self, ui: &mut Ui) {
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let button = button_width(ui, tr("Add"));
            let width = ui.available_width() - button - 10.0;
            let hint = fill("Program, such as {name}", &[("name", PROGRAM)]);
            let r = ui.add(field(&mut self.new_app, &hint, width).id(egui::Id::unique(APP)));
            let entered = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            // Whether it would be taken: a name can't have "=", and each program is listed once.
            let mut after = self.s.rules.clone();
            let can = rules::add(&mut after, &self.new_app);
            if can {
                // Something to begin with, as most who add one want this.
                rules::switch(&mut after, &self.new_app, 0, true);
            }
            let clicked = ui.add_enabled(can, egui::Button::new(tr("Add")).min_size(vec2(button, 32.0))).clicked();
            if can && (clicked || entered) {
                self.s.rules = after;
                self.new_app.clear();
                r.request_focus();
            }
        });
        ui.add_space(6.0);
    }
}

/// As wide as a button with this on it.
fn button_width(ui: &Ui, text: &str) -> f32 {
    let text = ui.painter().layout_no_wrap(text.into(), FontId::proportional(14.0), Color32::PLACEHOLDER);
    text.size().x + 2.0 * ui.spacing().button_padding.x
}

fn galley(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32, rows: usize) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple(text.into(), font, color, width);
    job.wrap.max_rows = rows;
    ui.painter().layout_job(job)
}

/// The × at the end of a row. True if clicked.
fn remove_button(ui: &mut Ui, row: egui::Rect) -> bool {
    let place = egui::Rect::from_min_max(pos2(row.right() - 28.0, row.center().y - 14.0), pos2(row.right(), row.center().y + 14.0));
    cross(&mut ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center)))).clicked()
}

/// The phrase, an arrow and the text it types. True if it's to be removed.
fn snippet_row(ui: &mut Ui, say: &str, text: &str) -> bool {
    let c = colors(ui);
    let width = ui.available_width();
    let phrase = galley(ui, say, FontId::new(14.0, bold()), c.text, 130.0, 3);
    let typed = galley(ui, text, FontId::proportional(14.0), c.text, width - 130.0 - 50.0 - 40.0, 4);
    let high = (phrase.size().y.max(typed.size().y) + 14.0).max(44.0);
    let (rect, r) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
    let y = rect.center().y;
    ui.painter().galley(pos2(rect.left(), y - phrase.size().y / 2.0), phrase, c.text);
    let at = |x: f32, dy: f32| pos2(rect.left() + 142.0 + x, y + dy);
    let stroke = Stroke::new(1.6, c.quiet);
    ui.painter().line_segment([at(0.0, 0.0), at(23.0, 0.0)], stroke);
    ui.painter().add(egui::Shape::line(vec![at(18.0, -5.0), at(23.0, 0.0), at(18.0, 5.0)], stroke));
    ui.painter().galley(pos2(rect.left() + 180.0, y - typed.size().y / 2.0), typed, c.text);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{say} → {text}")));
    remove_button(ui, rect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tr::{self, Ui as Speaks};

    fn window() -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        // The panel's mode doesn't look for microphones.
        let mut w = Window::new(Mode::Panel);
        w.take(Settings { words: Vec::new(), snippets: Vec::new(), rules: Vec::new(), ..settings::get() });
        (w, ctx)
    }

    fn enter(shift: bool) -> [Event; 2] {
        let modifiers = Modifiers { shift, ..Default::default() };
        [true, false].map(|pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers })
    }

    /// Draws one frame with the focus on this box.
    fn draw(w: &mut Window, ctx: &egui::Context, focus: &str, events: Vec<Event>) {
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(focus)));
        _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| {
            w.snippet_rows(ui);
            w.rule_rows(ui);
        });
    }

    #[test]
    fn typed_words_become_settings() {
        let (mut w, ctx) = window();
        let text = |t: &str| Event::Text(t.into());
        for events in [vec![], vec![text("Hovirka")], enter(false).to_vec(), enter(false).to_vec(), vec![text("гітхаб = GitHub")]] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(WORDS)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.words_tab(ui));
        }
        assert_eq!(w.words, "Hovirka\n\nгітхаб = GitHub"); // the empty line stays while typing
        assert_eq!(w.s.words, ["Hovirka", "гітхаб = GitHub"]);
    }

    #[test]
    fn enter_adds_a_snippet_and_shift_enter_breaks_the_line() {
        let (mut w, ctx) = window();
        w.s.snippets = vec!["broken".into()];
        let text = |t: &str| vec![Event::Text(t.into())];
        draw(&mut w, &ctx, SAY, vec![]);
        draw(&mut w, &ctx, SAY, text("sig"));
        draw(&mut w, &ctx, TEXT, vec![]);
        for events in [text("Best regards,"), enter(true).to_vec(), text("Olena")] {
            draw(&mut w, &ctx, TEXT, events);
        }
        assert_eq!(w.new_snippet.1, "Best regards,\nOlena");
        draw(&mut w, &ctx, TEXT, enter(false).to_vec());
        // What can't be read stays.
        assert_eq!(w.s.snippets, ["broken", r"sig = Best regards,\nOlena"]);
        assert_eq!(w.new_snippet, Default::default());
    }

    #[test]
    fn enter_adds_a_program_once() {
        let (mut w, ctx) = window();
        for name in ["slack", "Slack.exe"] {
            w.new_app.clear();
            draw(&mut w, &ctx, APP, vec![]);
            draw(&mut w, &ctx, APP, vec![Event::Text(name.into())]);
            draw(&mut w, &ctx, APP, enter(false).to_vec());
            draw(&mut w, &ctx, APP, vec![]);
        }
        assert_eq!(w.s.rules, ["slack = no-period"]);
    }

    #[test]
    fn long_rows_fit_in_both_languages() {
        let long = "Найдовше-імʼя-яке-можна-придумати".repeat(4);
        for (speaks, _) in Speaks::ALL {
            tr::set(speaks);
            let (mut w, ctx) = window();
            w.s.snippets = vec![format!("{long} = {long}"), format!("{} = {}", "довга фраза ".repeat(9), r"рядок\n".repeat(30))];
            w.s.rules = vec![format!("{long} = no-period, lowercase, no-breaks")];
            w.new_snippet = (long.clone(), long.clone());
            w.new_app = long.clone();
            let size = vec2(552.0, 700.0);
            let mut right = 0.0;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                _ = ctx.run_ui(input, |ui| {
                    w.snippet_rows(ui);
                    w.rule_rows(ui);
                    right = ui.min_rect().right();
                });
            }
            assert!(right <= size.x + 0.5, "{speaks:?}: {right}");
        }
    }
}
