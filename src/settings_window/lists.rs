//! The sections of the user's own text: their words, a chip for each; the slang; and the snippets and rules for programs,
//! each entry a row with its buttons.

use std::sync::{Arc, Mutex};

use eframe::egui::{self, Align, Color32, Event, FontId, Key, KeyboardShortcut, Layout, Modifiers, Popup, PopupCloseBehavior, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, vec2};

use super::*;
use crate::text::{rules, snippets};
use crate::settings::one_line;
use crate::tr::{fill, tr};
use crate::{platform, words};

/// The boxes for a new word, snippet and program.
const WORD: &str = "new word";
const SOUNDS: &str = "new word sounds";
const SAY: &str = "snippet phrase";
const TEXT: &str = "snippet text";
const APP: &str = "program name";
/// What the sections of words and programs keep while they're shown.
const TYPING: &str = "typing a word";
const CHOOSING: &str = "choosing a program";
/// Programs go by another name on each system.
// not translated:
const PROGRAM: &str = if cfg!(windows) {
    "telegram"
} else if cfg!(target_os = "macos") {
    "Telegram"
} else {
    "TelegramDesktop"
};

/// A word as its entry, with how it sounds if that is given. None if nothing is left, or "=" would make another of it.
fn word_entry(word: &str, sounds: &str) -> Option<String> {
    let (word, sounds) = (one_line(word), one_line(sounds));
    if word.is_empty() || word.contains('=') || sounds.contains('=') {
        return None;
    }
    Some(if sounds.is_empty() { word } else { format!("{sounds} = {word}") })
}

/// Adds a word, and how it sounds if that is given. False if there is nothing to add, or it is there already.
pub fn add_word(words: &mut Vec<String>, word: &str, sounds: &str) -> bool {
    let Some(entry) = word_entry(word, sounds).filter(|e| !words.contains(e)) else { return false };
    words.push(entry);
    true
}

/// The word of an entry, and how it sounds.
pub fn word_parts(entry: &str) -> (String, Option<String>) {
    match entry.split_once('=').map(|(sounds, word)| (word.trim(), sounds.trim())) {
        Some((word, sounds)) if !word.is_empty() && !sounds.is_empty() => (word.into(), Some(sounds.into())),
        // One with a side missing is shown as it is, to be removed.
        _ => (entry.trim().into(), None),
    }
}

/// The new word as typed, and those removed, each with its place, to be brought back.
#[derive(Clone, Default)]
struct Typing {
    word: String,
    sounds: String,
    gone: Vec<(usize, String)>,
}

/// The programs to choose from, once they're known, what is typed to find one, and whether its name is typed instead.
#[derive(Clone, Default)]
struct Programs {
    open: Arc<Mutex<Option<Vec<String>>>>,
    search: String,
    by_name: bool,
}

/// What a section keeps while it's shown. It's forgotten once a frame is drawn without it.
fn kept<T: Clone + Default + Send + Sync + 'static>(ui: &Ui, id: &str) -> T {
    let now = ui.ctx().cumulative_pass_nr();
    let kept: Option<(u64, T)> = ui.data(|d| d.get_temp(egui::Id::unique(id)));
    kept.filter(|k| now <= k.0 + 1).map_or_else(T::default, |k| k.1)
}

fn keep<T: Clone + Send + Sync + 'static>(ui: &Ui, id: &str, value: T) {
    let now = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(egui::Id::unique(id), (now, value)));
}

impl Window {
    pub(super) fn words_tab(&mut self, ui: &mut Ui) {
        section(ui, tr("Your words"));
        let mut typing: Typing = kept(ui, TYPING);
        card(ui, |ui| {
            self.new_word_row(ui, &mut typing);
            self.word_chips(ui, &mut typing);
        });
        keep(ui, TYPING, typing);
        caption(ui, tr("Hovirka will listen for these words and write them just like this. “How it sounds” can be left empty."));
    }

    /// Enter in either box adds, and a pasted list is added whole.
    fn new_word_row(&mut self, ui: &mut Ui, typing: &mut Typing) {
        let (word_id, sounds_id) = (egui::Id::unique(WORD), egui::Id::unique(SOUNDS));
        if ui.memory(|m| m.has_focus(word_id) || m.has_focus(sounds_id)) {
            let words = &mut self.s.words;
            // A box for one line would run them together.
            ui.input_mut(|i| {
                i.events.retain(|e| {
                    let Event::Paste(text) = e else { return true };
                    let all = words::lines(&text.replace('\r', "\n"));
                    if all.len() < 2 {
                        return true;
                    }
                    for (word, sounds) in all.iter().map(|l| word_parts(l)) {
                        add_word(words, &word, sounds.as_deref().unwrap_or(""));
                    }
                    false
                })
            });
        }
        let mut add = false;
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let button = button_width(ui, tr("Add"));
            let width = ui.available_width() - button - 16.0;
            for (text, id, hint, part) in [(&mut typing.word, word_id, tr("Word or name"), 0.5), (&mut typing.sounds, sounds_id, tr("How it sounds"), 0.36)] {
                let r = ui.add(field(text, hint, width * part - 20.0).id(id));
                add |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add |= accent_button(ui, tr("Add"), true).clicked());
        });
        ui.add_space(8.0);
        if add {
            if add_word(&mut self.s.words, &typing.word, &typing.sounds) {
                typing.word.clear();
                typing.sounds.clear();
            }
            ui.memory_mut(|m| m.request_focus(word_id));
        }
    }

    /// Every word with a × to remove it; then the last one removed, to be brought back.
    fn word_chips(&mut self, ui: &mut Ui, typing: &mut Typing) {
        let c = colors(ui);
        let mut remove = None;
        if !self.s.words.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                let room = ui.available_width() - 48.0;
                for (i, entry) in self.s.words.iter().enumerate() {
                    if word_chip(ui, i, entry, room) {
                        remove = Some(i);
                    }
                }
            });
            ui.add_space(8.0);
        }
        if let Some(i) = remove {
            typing.gone.push((i, self.s.words.remove(i)));
        }
        let Some((_, entry)) = typing.gone.last() else { return };
        let text = fill("Removed: {word}", &[("word", &word_parts(entry).0)]);
        let mut back = false;
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
            back = link(ui, tr("Bring back")).clicked();
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(egui::Label::new(egui::RichText::new(text).size(12.5).color(c.quiet)).truncate());
            });
        });
        ui.add_space(4.0);
        if back && let Some((at, entry)) = typing.gone.pop() && !self.s.words.contains(&entry) {
            self.s.words.insert(at.min(self.s.words.len()), entry);
        }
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
        let mut programs: Programs = kept(ui, CHOOSING);
        card(ui, |ui| {
            for (name, on) in rules::list(&self.s.rules) {
                self.rule_row(ui, &name, on);
                line(ui);
            }
            if programs.by_name {
                self.new_app_row(ui);
            } else {
                self.choose_app_row(ui, &mut programs);
            }
        });
        keep(ui, CHOOSING, programs);
        caption(ui, tr("For a chosen program the text can go without a full stop, without a capital, or in one line."));
        caption(ui, tr("Choose from the programs that are open: there’s no need to know a file’s name."));
    }

    /// The link that opens the list of the open programs.
    fn choose_app_row(&mut self, ui: &mut Ui, programs: &mut Programs) {
        row(ui, |ui| {
            let button = link(ui, tr("+  Choose a program…"));
            if button.clicked() {
                programs.search.clear();
                programs.open = Default::default();
                if self.real {
                    // Asking the system may take a while.
                    let (open, ctx) = (programs.open.clone(), ui.ctx().clone());
                    std::thread::spawn(move || {
                        let all = platform::open_apps();
                        *open.lock().unwrap() = Some(all);
                        ctx.request_repaint();
                    });
                }
            }
            Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                ui.set_width(260.0);
                self.app_list(ui, programs);
            });
        });
    }

    /// The open programs that have no rules yet, with a box to find one, and a way to type a name instead.
    fn app_list(&mut self, ui: &mut Ui, programs: &mut Programs) {
        compact(ui);
        ui.add(egui::TextEdit::singleline(&mut programs.search).desired_width(f32::INFINITY).hint_text(tr("Search"))).request_focus();
        let open = programs.open.lock().unwrap().clone();
        let Some(open) = open else {
            quiet(ui, tr("Looking…"));
            return;
        };
        let search = programs.search.to_lowercase();
        ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
            for name in open.iter().filter(|a| a.to_lowercase().contains(&search)) {
                let mut after = self.s.rules.clone();
                if rules::add(&mut after, name) && ui.selectable_label(false, name).clicked() {
                    // Something to begin with, as most who add one want this.
                    rules::switch(&mut after, name, 0, true);
                    self.s.rules = after;
                    ui.close();
                }
            }
        });
        line(ui);
        if link(ui, tr("Not in the list: type its name")).clicked() {
            programs.by_name = true;
            ui.memory_mut(|m| m.request_focus(egui::Id::unique(APP)));
            ui.close();
        }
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

/// A word, and how it sounds, with a ×. True if that was clicked.
fn word_chip(ui: &mut Ui, at: usize, entry: &str, room: f32) -> bool {
    let c = colors(ui);
    let (word, sounds) = word_parts(entry);
    let font = FontId::proportional(13.0);
    let mut job = LayoutJob::default();
    job.wrap.max_width = room;
    job.wrap.max_rows = 1;
    job.append(&word, 0.0, egui::TextFormat::simple(font.clone(), c.text));
    if let Some(sounds) = &sounds {
        job.append(&format!(" · {sounds}"), 0.0, egui::TextFormat::simple(font, c.quiet));
    }
    let text = ui.painter().layout_job(job);
    let (rect, r) = ui.allocate_exact_size(vec2(text.size().x + 44.0, 30.0), Sense::hover());
    ui.painter().rect(rect, 15.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
    let elided = text.elided;
    ui.painter().galley(pos2(rect.left() + 12.0, rect.center().y - text.size().y / 2.0), text, c.text);
    let name = sounds.map_or_else(|| word.clone(), |s| format!("{word} · {s}"));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    if elided {
        r.on_hover_text(&name);
    }
    let place = egui::Rect::from_center_size(pos2(rect.right() - 17.0, rect.center().y), vec2(22.0, 22.0));
    let r = ui.interact(place, egui::Id::unique(("word", at)), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().circle_filled(place.center(), 11.0, c.hover);
    }
    let stroke = Stroke::new(1.3, if r.hovered() { c.bad } else { c.quiet });
    let x = place.shrink(7.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {name}", tr("Remove"))));
    r.clicked()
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

    /// Draws one frame of the words, with the focus on this box.
    fn words(w: &mut Window, ctx: &egui::Context, focus: &str, events: Vec<Event>) {
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(focus)));
        _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.words_tab(ui));
    }

    fn click(at: egui::Pos2) -> Vec<Event> {
        let button = |pressed| Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        vec![Event::PointerMoved(at), button(true), button(false)]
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
    fn enter_adds_the_typed_word() {
        let (mut w, ctx) = window();
        let text = |t: &str| vec![Event::Text(t.into())];
        words(&mut w, &ctx, WORD, vec![]);
        words(&mut w, &ctx, WORD, text("GitHub"));
        words(&mut w, &ctx, SOUNDS, vec![]);
        words(&mut w, &ctx, SOUNDS, text("гітхаб"));
        words(&mut w, &ctx, SOUNDS, enter(false).to_vec());
        assert_eq!(w.s.words, ["гітхаб = GitHub"]);
        // Both boxes are empty again.
        words(&mut w, &ctx, WORD, text("Rust"));
        words(&mut w, &ctx, WORD, enter(false).to_vec());
        assert_eq!(w.s.words, ["гітхаб = GitHub", "Rust"]);
    }

    #[test]
    fn a_pasted_list_is_added_whole() {
        let (mut w, ctx) = window();
        words(&mut w, &ctx, WORD, vec![]);
        words(&mut w, &ctx, WORD, vec![Event::Paste("Олена\r\n\r\nгітхаб = GitHub\r\nОлена\n= x\n".into())]);
        assert_eq!(w.s.words, ["Олена", "гітхаб = GitHub"]);
        // One line goes into the box.
        words(&mut w, &ctx, WORD, vec![Event::Paste("Rust\n".into())]);
        words(&mut w, &ctx, WORD, enter(false).to_vec());
        assert_eq!(w.s.words, ["Олена", "гітхаб = GitHub", "Rust"]);
    }

    #[test]
    fn a_removed_word_comes_back_while_the_section_is_open() {
        let (mut w, ctx) = window();
        w.s.words = vec!["Олена".into(), "Rust".into(), "Claude".into()];
        words(&mut w, &ctx, WORD, vec![]);
        let cross = ctx.read_response(egui::Id::unique(("word", 1))).unwrap().rect.center();
        words(&mut w, &ctx, WORD, click(cross));
        assert_eq!(w.s.words, ["Олена", "Claude"]);
        assert_eq!(kept_words(&ctx).gone, [(1, "Rust".to_string())]);
        // Another section, and it's forgotten.
        for _ in 0..2 {
            _ = ctx.run_ui(Default::default(), |ui| w.snippet_rows(ui));
        }
        words(&mut w, &ctx, WORD, vec![]);
        assert!(kept_words(&ctx).gone.is_empty());
    }

    fn kept_words(ctx: &egui::Context) -> Typing {
        ctx.data(|d| d.get_temp::<(u64, Typing)>(egui::Id::unique(TYPING))).unwrap().1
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
            // As after "Not in the list".
            _ = ctx.run_ui(Default::default(), |ui| keep(ui, CHOOSING, Programs { by_name: true, ..Default::default() }));
            draw(&mut w, &ctx, APP, vec![]);
            draw(&mut w, &ctx, APP, vec![Event::Text(name.into())]);
            draw(&mut w, &ctx, APP, enter(false).to_vec());
            draw(&mut w, &ctx, APP, vec![]);
        }
        assert_eq!(w.s.rules, ["slack = no-period"]);
    }

    #[test]
    fn a_program_is_chosen_from_the_open_ones() {
        let (mut w, ctx) = window();
        w.s.rules = vec!["slack = no-breaks".into()];
        let mut programs = Programs::default();
        *programs.open.lock().unwrap() = Some(vec!["slack".into(), "telegram".into()]);
        let mut frame = |w: &mut Window, events: Vec<Event>| {
            let out = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.app_list(ui, &mut programs));
            out.shapes.iter().filter_map(|s| match &s.shape {
                egui::Shape::Text(t) => Some((t.galley.text().to_string(), t.pos + t.galley.size() / 2.0)),
                _ => None,
            }).collect::<Vec<_>>()
        };
        frame(&mut w, vec![]);
        let shown = frame(&mut w, vec![]);
        // What has rules already isn't offered.
        assert!(!shown.iter().any(|t| t.0 == "slack"), "{shown:?}");
        let at = shown.iter().find(|t| t.0 == "telegram").unwrap().1;
        frame(&mut w, click(at));
        assert_eq!(w.s.rules, ["slack = no-breaks", "telegram = no-period"]);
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
            w.s.words = vec![long.clone(), format!("{long} = {long}")];
            let size = vec2(552.0, 700.0);
            let mut right = 0.0;
            for _ in 0..3 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)), ..Default::default() };
                _ = ctx.run_ui(input, |ui| {
                    w.words_tab(ui);
                    w.snippet_rows(ui);
                    w.rule_rows(ui);
                    right = ui.min_rect().right();
                });
            }
            assert!(right <= size.x + 0.5, "{speaks:?}: {right}");
        }
    }
}
