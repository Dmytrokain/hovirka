//! The settings: the tabs, which are always in sight, and under them the chosen one, which scrolls.

use eframe::egui::{self, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::*;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Tab {
    #[default]
    Languages,
    Dictation,
    Words,
    Ai,
    Look,
    Help,
}

impl Tab {
    /// Each with its title, and its name on the command line.
    pub(super) const ALL: [(Tab, &str, &str); 6] = [
        (Tab::Languages, "Languages", "languages"),
        (Tab::Dictation, "Dictation", "dictation"),
        (Tab::Words, "Words", "words"),
        (Tab::Ai, "AI", "ai"),
        (Tab::Look, "Look", "look"),
        (Tab::Help, "Help", "help"),
    ];

    pub(super) fn named(name: &str) -> Tab {
        Tab::ALL.iter().find(|t| t.2 == name).map_or(Tab::default(), |t| t.0)
    }
}

impl Window {
    pub(super) fn settings(&mut self, ui: &mut Ui) {
        self.tab_bar(ui);
        // Each scrolls by itself.
        ScrollArea::vertical().id_salt(("tab", self.tab as u8, self.slang.open.map(|s| s.id))).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(24, 6)).show(ui, |ui| {
                if let Some(p) = &self.problem {
                    ui.add(egui::Label::new(RichText::new(p).color(colors(ui).bad)).wrap());
                }
                match self.tab {
                    Tab::Languages => self.languages_tab(ui),
                    Tab::Dictation => self.dictation_tab(ui),
                    Tab::Words => self.words_tab(ui),
                    Tab::Ai => self.ai_tab(ui),
                    Tab::Look => self.look_tab(ui),
                    Tab::Help => self.help_tab(ui),
                }
            });
        });
    }

    /// The titles in a row. Tab goes over them as over any buttons, and the arrows choose the one beside.
    fn tab_bar(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.0), Sense::hover());
        ui.painter().hline(all.x_range(), all.bottom(), Stroke::new(1.0, c.line));
        let id = |i: usize| egui::Id::unique(("tab", i));
        let mut left = all.left() + 24.0;
        let mut next = None;
        for (i, (tab, title, _)) in Tab::ALL.into_iter().enumerate() {
            let on = self.tab == tab;
            let font = if on { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) };
            let text = ui.painter().layout_no_wrap(title.into(), font, if on { c.text } else { c.quiet });
            let part = egui::Rect::from_min_size(pos2(left, all.bottom() - 36.0), vec2(text.size().x + 22.0, 36.0));
            left = part.right();
            let r = ui.interact(part, id(i), Sense::click());
            if r.hovered() {
                ui.painter().rect_filled(part.shrink2(vec2(0.0, 4.0)), 5.0, c.hover);
            }
            ui.painter().galley(part.center() - text.size() / 2.0, text, c.text);
            if on {
                ui.painter().hline(part.x_range(), all.bottom() - 1.0, Stroke::new(2.0, accent_text(ui)));
            }
            if r.has_focus() {
                ui.painter().rect_stroke(part.shrink2(vec2(0.0, 4.0)), 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
                // Or the arrows would only move the focus.
                ui.memory_mut(|m| m.set_focus_lock_filter(r.id, egui::EventFilter { horizontal_arrows: true, ..Default::default() }));
                let (back, on_) = ui.input(|i| (i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight)));
                let count = Tab::ALL.len();
                if back || on_ {
                    next = Some((i + if on_ { 1 } else { count - 1 }) % count);
                }
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, title));
            if r.clicked() {
                self.tab = tab;
                // So that the arrows work right after a click.
                r.request_focus();
            }
        }
        if let Some(i) = next {
            self.tab = Tab::ALL[i].0;
            ui.memory_mut(|m| m.request_focus(id(i)));
            ui.ctx().request_repaint();
        }
    }
}
