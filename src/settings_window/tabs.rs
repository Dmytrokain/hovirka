//! The settings: the menu at the side, and beside it the chosen section, which scrolls.

mod results;

use eframe::egui::{self, Align, FontId, Frame, Key, Layout, Margin, Modifiers, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::*;
use crate::look::Windows;
use crate::{platform, sounds};
use crate::tr::{self, fill, tr};
pub(super) use results::Found;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Tab {
    #[default]
    Languages,
    Dictation,
    Talks,
    Words,
    Slang,
    Snippets,
    Apps,
    Ai,
    Look,
    Help,
}

impl Tab {
    /// Each with its title, and its name on the command line.
    pub(super) const ALL: [(Tab, &str, &str); 10] = [
        (Tab::Languages, "Languages", "languages"),
        (Tab::Dictation, "Dictation", "dictation"),
        (Tab::Talks, "Conversations", "talks"),
        (Tab::Words, "Words", "words"),
        (Tab::Slang, "Slang", "slang"),
        (Tab::Snippets, "Snippets", "snippets"),
        (Tab::Apps, "Apps", "apps"),
        (Tab::Ai, "AI", "ai"),
        (Tab::Look, "Look", "look"),
        (Tab::Help, "Help", "help"),
    ];

    pub(super) fn named(name: &str) -> Tab {
        Tab::ALL.iter().find(|t| t.2 == name).map_or(Tab::default(), |t| t.0)
    }

    /// The heading above the group of the menu that begins with this one.
    fn group(self) -> Option<&'static str> {
        match self {
            Tab::Words => Some("MY TEXT"),
            Tab::Ai => Some("MORE"),
            _ => None,
        }
    }
}

const MENU_WIDTH: f32 = 210.0;
/// The box above the menu.
const FIND_SETTING: &str = "find a setting";

impl Window {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        let all = ui.available_rect_before_wrap();
        let split = all.left() + MENU_WIDTH;
        let part = |ui: &mut Ui, rect| ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
        let mut side = part(ui, all.with_max_x(split));
        self.menu(&mut side);
        let used = side.min_rect();
        ui.painter().vline(split, all.y_range(), Stroke::new(1.0, colors(ui).line));
        let mut body = part(ui, all.with_min_x(split + 1.0));
        self.body(&mut body);
        ui.expand_to_include_rect(used.union(body.min_rect()));
    }

    fn body(&mut self, ui: &mut Ui) {
        // Each scrolls by itself, and so do the results of a search.
        let searching = !self.query.trim().is_empty();
        ScrollArea::vertical().id_salt(("tab", self.tab as u8, self.slang.open.map(|s| s.id), searching)).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 24, right: 24, top: 8, bottom: 20 }).show(ui, |ui| {
                if let Some(p) = &self.problem {
                    ui.add(egui::Label::new(RichText::new(p).color(colors(ui).bad)).wrap());
                }
                if searching {
                    return self.results(ui);
                }
                // What is out of sight isn't drawn, and the found row has to be, to be looked for.
                if self.found.as_ref().is_some_and(|f| !f.scrolled) {
                    ui.set_clip_rect(ui.clip_rect().expand2(vec2(0.0, 10_000.0)));
                }
                match self.tab {
                    Tab::Languages => self.languages_tab(ui),
                    Tab::Dictation => self.dictation_tab(ui),
                    Tab::Talks => self.talks_tab(ui),
                    Tab::Words => self.words_tab(ui),
                    Tab::Slang => self.slang_tab(ui),
                    Tab::Snippets => self.snippet_rows(ui),
                    Tab::Apps => self.rule_rows(ui),
                    Tab::Ai => self.ai_tab(ui),
                    Tab::Look => self.look_tab(ui),
                    Tab::Help => self.help_tab(ui),
                }
                self.mark_found(ui);
            });
        });
    }

    /// The sections, one under another. Tab goes over them as over any buttons, and the arrows choose the next one.
    fn menu(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let id = |i: usize| egui::Id::unique(("tab", i));
        let mut next = None;
        Frame::new().inner_margin(Margin::symmetric(10, 12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 2.0;
            self.search_box(ui);
            for (i, (tab, title, _)) in Tab::ALL.into_iter().enumerate() {
                if let Some(group) = tab.group() {
                    ui.add_space(8.0);
                    let heading = RichText::new(tr(group)).size(11.0).family(bold()).color(c.quiet);
                    Frame::new().inner_margin(Margin { left: 10, right: 0, top: 0, bottom: 2 }).show(ui, |ui| ui.label(heading));
                }
                let on = self.tab == tab && self.query.trim().is_empty();
                let title = tr(title);
                let (part, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
                let r = ui.interact(part, id(i), Sense::click());
                if on || r.hovered() {
                    ui.painter().rect_filled(part, 5.0, if on { c.card } else { c.hover });
                }
                if on {
                    let bar = egui::Rect::from_min_size(part.min + vec2(0.0, 7.0), vec2(3.0, part.height() - 14.0));
                    ui.painter().rect_filled(bar, 1.5, accent_text(ui));
                }
                icon(ui.painter(), pos2(part.left() + 18.0, part.center().y), tab_icon(tab), c.text);
                let font = if on { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) };
                ui.painter().text(pos2(part.left() + 36.0, part.center().y), egui::Align2::LEFT_CENTER, title, font, c.text);
                if r.has_focus() {
                    ui.painter().rect_stroke(part, 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
                    // Or the arrows would only move the focus.
                    ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { vertical_arrows: true, ..Default::default() }));
                    let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
                    let count = Tab::ALL.len();
                    if up || down {
                        next = Some((i + if down { 1 } else { count - 1 }) % count);
                    }
                }
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, title));
                if r.clicked() {
                    self.go(tab);
                    // So that the arrows work right after a click.
                    r.request_focus();
                }
            }
        });
        if let Some(i) = next {
            self.go(Tab::ALL[i].0);
            ui.memory_mut(|m| m.request_focus(id(i)));
            ui.ctx().request_repaint();
        }
    }

    /// To a section from its start: an opened set of slang is closed, and a search is over.
    fn go(&mut self, tab: Tab) {
        self.tab = tab;
        self.slang.open = None;
        self.found = None;
        self.query.clear();
    }

    /// Ctrl+F goes to it, and Esc empties it.
    fn search_box(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let id = egui::Id::unique(FIND_SETTING);
        if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        // While a key is being chosen, Esc is about that.
        if self.choosing.is_none() && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.query.clear();
        }
        let edge = if self.query.is_empty() { c.line } else { accent_text(ui) };
        Frame::new().fill(c.control).stroke(Stroke::new(1.0, edge)).corner_radius(5).inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
            // Or the row would be as tall as a button, with the words at its top.
            ui.spacing_mut().interact_size.y = 20.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (at, _) = ui.allocate_exact_size(vec2(16.0, 20.0), Sense::hover());
                icon(ui.painter(), at.center(), Icon::Find, c.quiet);
                ui.add(egui::TextEdit::singleline(&mut self.query).id(id).frame(Frame::NONE).margin(Margin::ZERO).desired_width(f32::INFINITY).hint_text(tr("Find")));
            });
        });
        ui.add_space(6.0);
    }

    /// A row of a section with a setting's name and what changes it.
    pub(super) fn setting_row(&mut self, ui: &mut Ui, title: &str) {
        row(ui, |ui| {
            ui.label(tr(title));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.control(ui, title));
        });
    }

    /// The switch or choice of a setting, by its title: the same in its section and among the results of a search. False
    /// if it has none that is simple enough for that.
    pub(super) fn control(&mut self, ui: &mut Ui, title: &str) -> bool {
        let name = tr(title);
        match title {
            "Hands-free" => _ = switch(ui, &mut self.s.hands_free, name),
            "Spoken commands" => _ = switch(ui, &mut self.s.commands, name),
            "Leave out \"um\"" => _ = switch(ui, &mut self.s.fillers, name),
            "Show live words while speaking" => _ = switch(ui, &mut self.s.live, name),
            "Say hello when it starts" => _ = switch(ui, &mut self.s.greet, name),
            "Moving icon" => _ = switch(ui, &mut self.s.moving, name),
            "Milestones" => _ = switch(ui, &mut self.s.milestones, name),
            "Sounds of dictation" => {
                let names = sounds::Set::ALL.map(|s| tr(s.name()));
                if let Some(i) = segments(ui, &names, self.s.sounds as usize) {
                    self.s.sounds = sounds::Set::ALL[i];
                    // Once, to hear what was chosen.
                    if self.real {
                        sounds::play(self.s.sounds, sounds::Sound::Start);
                    }
                }
            }
            "Start when you sign in" => {
                let mut on = self.autostart;
                if switch(ui, &mut on, name) && self.real {
                    match platform::set_autostart(on) {
                        Ok(()) => self.autostart = on,
                        Err(e) => self.problem = Some(fill("Can't change the startup setting: {error}", &[("error", &e.to_string())])),
                    }
                }
            }
            "Microphone" => self.mic_choice(ui),
            "Conversation language" => self.talk_lang_choice(ui),
            "Remind me to tell the others" => _ = switch(ui, &mut self.s.talk_remind, name),
            "Remove the echo" => _ = switch(ui, &mut self.s.talk_echo, name),
            "Keep the texts" => self.talk_keep_choice(ui),
            "Languages you no longer use" => return self.delete_button(ui),
            "Rewrite with AI" => _ = switch(ui, &mut self.s.cloud, name),
            "Wave that moves with your voice" => _ = switch(ui, &mut self.s.look.wave, name),
            "Language and key beside it" => _ = switch(ui, &mut self.s.look.tags, name),
            "Size" => {
                // not translated: sizes as on clothes
                const SIZES: [&str; 4] = ["S", "M", "L", "XL"];

                if let Some(i) = segments(ui, &SIZES, self.s.look.size) {
                    self.s.look.size = i;
                }
            }
            "Lines" => {
                if let Some(i) = segments(ui, &["1", "2", "3"], self.s.look.lines.saturating_sub(1)) {
                    self.s.look.lines = i + 1;
                }
            }
            "Background" => {
                if let Some(i) = segments(ui, &[tr("Soft"), tr("Solid")], self.s.look.solid as usize) {
                    self.s.look.solid = i == 1;
                }
            }
            "Language of the windows" => {
                const UIS: [Option<tr::Ui>; 3] = [None, Some(tr::Ui::English), Some(tr::Ui::Ukrainian)];
                // Each language by its own name, so that it's found from the other one.
                let names = [
                    tr("As the system"),
                    "English",    // not translated
                    "Українська", // not translated
                ];
                if let Some(i) = segments(ui, &names, UIS.iter().position(|u| *u == self.s.ui).unwrap_or(0)) {
                    self.s.ui = UIS[i];
                    // At once, and not only when the settings are saved.
                    tr::set(tr::Ui::choose(self.s.ui, platform::ui_language().as_deref()));
                    ui.ctx().request_repaint();
                }
            }
            "Light or dark" => {
                const ALL: [Windows; 3] = [Windows::System, Windows::Light, Windows::Dark];
                let chosen = ALL.iter().position(|w| *w == self.s.look.windows).unwrap_or(0);
                if let Some(i) = segments(ui, &[tr("As the system"), tr("Light"), tr("Dark")], chosen) {
                    self.s.look.windows = ALL[i];
                }
            }
            _ => return false,
        }
        true
    }
}

fn tab_icon(tab: Tab) -> Icon {
    match tab {
        Tab::Languages => Icon::Globe,
        Tab::Dictation => Icon::Microphone,
        Tab::Talks => Icon::Talk,
        Tab::Words => Icon::Letter,
        Tab::Slang => Icon::Speech,
        Tab::Snippets => Icon::Lines,
        Tab::Apps => Icon::Program,
        Tab::Ai => Icon::Spark,
        Tab::Look => Icon::Half,
        Tab::Help => Icon::Question,
    }
}

#[cfg(test)]
mod tests;
