//! The small panel by the tray icon.

use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, Pos2, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::*;
use crate::features::{self, Feature};
use crate::platform::{self, Access};
use crate::tr::{fill, tr};
use crate::{langs, learn, models};

/// The box in the panel for correcting the last text.
const LAST: &str = "last text";
/// Kept in egui's memory: whether that box is open, and which of the texts was copied last.
const FIXING: &str = "fixing";
const COPIED: &str = "copied";
pub(super) const PANEL_WIDTH: f32 = 340.0;

impl Window {
    // ---- The panel ----

    pub(super) fn panel(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let ready = self.all_ready() && self.permissions.iter().all(|p| p.access == Access::Granted);
        ui.horizontal(|ui| {
            mark(ui, 32.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let own = "Hovirka"; // not translated
                ui.label(RichText::new(own).family(bold()));
                let (text, color) = if !ready {
                    (tr("Finish setting up to start"), c.quiet)
                } else if self.paused {
                    (tr("Paused"), c.quiet)
                } else {
                    (tr("Ready · hold a key to dictate"), c.good)
                };
                ui.label(RichText::new(text).size(12.0).color(color));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = !self.paused;
                if switch(ui, &mut on, tr("Dictation")) {
                    self.paused = !on;
                    platform::tell_running(if on { platform::Tell::Resume } else { platform::Tell::Pause });
                }
            });
        });
        ui.add_space(4.0);
        if !ready && accent_button(ui, tr("Finish setting up…"), true).clicked() {
            platform::tell_running(platform::Tell::Setup);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        self.keys_card(ui);
        self.texts_card(ui);
        // With several texts a tip would push the top of the panel off a low screen: 1080 pixels at 150% are 720 points.
        let low = ui.input(|i| i.viewport().monitor_size).is_some_and(|m| m.y < 900.0);
        if ready && !(low && self.recent.len() > 1) {
            self.tip_card(ui);
        }
        if let Some(p) = &self.problem {
            ui.colored_label(c.bad, p);
        }
        ui.add_space(4.0);
        line(ui);
        ui.add_space(2.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for (title, tell) in [
            ("Settings…", Some(platform::Tell::Settings)),
            ("Check for updates…", Some(platform::Tell::Update)),
            ("Quit Hovirka", None),
        ] {
            if matches!(tell, Some(platform::Tell::Update)) && !self.updates {
                continue;
            }
            if menu_row(ui, tr(title)) {
                match tell {
                    Some(t) => platform::tell_running(t),
                    None => platform::quit_running(),
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// The key of each language, and the microphone. Only its choice: the panel never opens it.
    fn keys_card(&mut self, ui: &mut Ui) {
        let wanted = self.wanted();
        card(ui, |ui| {
            let any = !wanted.is_empty();
            for (i, m) in wanted.into_iter().enumerate() {
                row(ui, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        keycap(ui, &self.s.binds[i].key.shown());
                        // Only what stands in the way is said.
                        if let Some(m) = m.filter(|m| models::find(m).is_none()) {
                            self.status(ui, m, false);
                        }
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            ui.add(egui::Label::new(tr(langs::name(&self.s.binds[i].lang).unwrap_or("?"))).truncate());
                        });
                    });
                });
            }
            if any {
                line(ui);
            }
            row(ui, |ui| {
                let (r, _) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                icon(ui.painter(), r.center(), Icon::Microphone, colors(ui).quiet);
                let closed = &mut ui.visuals_mut().widgets.inactive;
                (closed.weak_bg_fill, closed.bg_stroke) = (Color32::TRANSPARENT, Stroke::NONE);
                self.mic_choice(ui);
            });
        });
    }

    /// The last texts, each to be copied; in the newest a word can be corrected, and remembered.
    fn texts_card(&mut self, ui: &mut Ui) {
        if self.recent.is_empty() {
            return;
        }
        let c = colors(ui);
        let (fixing_id, copied_id) = (egui::Id::unique(FIXING), egui::Id::unique(COPIED));
        let mut fixing = ui.data(|d| d.get_temp::<bool>(fixing_id)).unwrap_or(false);
        let mut copied = ui.data(|d| d.get_temp::<usize>(copied_id));
        ui.add_space(2.0);
        Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin { left: 12, right: 8, top: 10, bottom: 6 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("LAST TEXTS")).size(11.0).family(bold()).color(c.quiet));
                // Said here, so that no text moves.
                if copied.is_some() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(tr("Copied")).size(12.0).color(c.good)));
                }
            });
            for i in 0..self.recent.len() {
                if i > 0 {
                    line(ui);
                }
                let edited = i == 0 && fixing;
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                    if copy_button(ui, copied == Some(i)) {
                        ui.ctx().copy_text(if i == 0 { &self.corrected } else { &self.recent[i] }.clone());
                        copied = Some(i);
                        ui.ctx().request_repaint();
                    }
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        if edited {
                            let edit = egui::TextEdit::multiline(&mut self.corrected).id(egui::Id::unique(LAST)).desired_rows(1).desired_width(f32::INFINITY);
                            if ScrollArea::vertical().id_salt(LAST).max_height(100.0).show(ui, |ui| ui.add(edit)).inner.changed() {
                                self.suggested = learn::suggest(&self.last, &self.corrected);
                                copied = copied.filter(|&n| n != 0);
                            }
                        } else {
                            let (text, color) = if i == 0 { (&self.corrected, c.text) } else { (&self.recent[i], c.quiet) };
                            short(ui, text, if i == 0 { 2 } else { 1 }, color);
                        }
                    });
                });
                if edited {
                    if self.suggested.is_empty() {
                        quiet(ui, tr("Correct a word here, and it can be remembered."));
                    }
                    // More would push the panel off the screen.
                    for entry in self.suggested.iter().take(3).cloned().collect::<Vec<_>>() {
                        self.remember(ui, entry);
                    }
                } else if i == 0 && link(ui, tr("Fix a word")).clicked() {
                    fixing = true;
                    ui.memory_mut(|m| m.request_focus(egui::Id::unique(LAST)));
                    ui.ctx().request_repaint();
                }
            }
        });
        ui.data_mut(|d| {
            d.insert_temp(fixing_id, fixing);
            if let Some(n) = copied {
                d.insert_temp(copied_id, n);
            } else {
                d.remove::<usize>(copied_id);
            }
        });
        caption(ui, tr("The texts are gone when you quit Hovirka. They are never saved to disk."));
    }

    /// A tip about something this user hasn't tried: one at a time.
    fn tip_card(&mut self, ui: &mut Ui) {
        let Some((feature, text)) = *self.tip.get_or_insert_with(|| features::tip(&self.s)) else { return };
        let c = colors(ui);
        let (mut shut, mut try_it, mut list) = (false, false, false);
        ui.add_space(2.0);
        Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin { left: 12, right: 8, top: 4, bottom: 6 }).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("DID YOU KNOW")).size(11.0).family(bold()).color(c.quiet));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| shut = cross(ui).clicked());
            });
            ui.add(egui::Label::new(tr(text)).wrap());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                try_it = link(ui, tr("Try it")).clicked();
                list = link(ui, tr("All it can do")).clicked();
            });
        });
        if shut || try_it {
            self.close_tip(feature);
        }
        let open = match feature.section() {
            Some(tab) if try_it => Some(open_tab(tab)),
            _ if list => Some(open_list()),
            _ => None,
        };
        // A test has no windows to open.
        if let Some(opened) = open.filter(|_| self.real) {
            match opened {
                Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                Err(e) => self.problem = Some(e),
            }
        }
    }

    fn close_tip(&mut self, feature: Feature) {
        features::close_tip(&mut self.s, feature);
        self.tip = Some(None);
    }

    /// An entry learnt from the correction, and buttons to add it. Nothing is added without a click.
    pub(super) fn remember(&mut self, ui: &mut Ui, entry: String) {
        ui.add(egui::Label::new(fill("Remember: {entry}", &[("entry", &entry)])).wrap());
        let known = self.s.words.contains(&entry);
        let mut cases = learn::forms(&entry);
        cases.retain(|e| !self.s.words.contains(e));
        ui.horizontal(|ui| {
            if known {
                quiet(ui, tr("In your words"));
            } else if ui.button(tr("Remember")).clicked() {
                self.add_words(vec![entry]);
            }
            if !cases.is_empty() && ui.button(tr("Add other cases")).on_hover_text(cases.join("\n")).clicked() {
                self.add_words(cases);
            }
        });
    }

    pub(super) fn add_words(&mut self, entries: Vec<String>) {
        self.s.words.extend(entries);
        self.words = self.s.words.join("\n");
    }

    /// The panel sits above the tray, at the bottom right, and goes away when it loses focus.
    pub(super) fn place_panel(&mut self, ctx: &egui::Context, height: f32) {
        let (monitor, focused) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().focused));
        // Sized once its contents are known, and again when a suggestion appears.
        if self.frames == 2 || self.frames > 2 && (height - self.height).abs() > 0.5 {
            self.height = height;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(PANEL_WIDTH, height)));
            if let Some(m) = monitor {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(m.x - PANEL_WIDTH - 12.0, m.y - height - 60.0)));
            }
        }
        if self.frames == 2 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        match focused {
            Some(true) => self.was_focused = true,
            Some(false) if self.was_focused => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
    }
}

/// A text in so many lines at most, ending in "…" if there is more.
fn short(ui: &mut Ui, text: &str, lines: usize, color: Color32) {
    // An empty line would take one of them.
    let shown = text.lines().filter(|l| !l.trim().is_empty()).collect::<Vec<_>>().join("\n");
    let mut job = LayoutJob::simple(shown, FontId::proportional(14.0), color, ui.available_width());
    job.wrap.max_rows = lines;
    let galley = ui.painter().layout_job(job);
    // As high as the button beside it, at least.
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y.max(20.0) + 8.0), Sense::hover());
    ui.painter().galley(pos2(r.left(), r.center().y - galley.size().y / 2.0), galley, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// Two sheets, or a check mark once copied. True if clicked.
fn copy_button(ui: &mut Ui, copied: bool) -> bool {
    let c = colors(ui);
    let name = if copied { tr("Copied") } else { tr("Copy this text") };
    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 5.0, c.hover);
    }
    let at = |x: f32, y: f32| r.center() + vec2(x, y);
    if copied {
        ui.painter().add(egui::Shape::line(vec![at(-5.0, 0.5), at(-1.5, 4.0), at(5.5, -3.5)], Stroke::new(1.6, c.good)));
    } else {
        let stroke = Stroke::new(1.2, c.text);
        ui.painter().rect_stroke(egui::Rect::from_min_max(at(-2.5, -2.5), at(6.0, 6.0)), 2.0, stroke, StrokeKind::Middle);
        ui.painter().add(egui::Shape::line(vec![at(-5.0, 3.0), at(-6.0, 2.0), at(-6.0, -5.0), at(-5.0, -6.0), at(2.0, -6.0), at(3.0, -5.0)], stroke));
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let resp = resp.on_hover_text(name);
    resp.clicked()
}

/// A row of the panel's menu. True if clicked.
fn menu_row(ui: &mut Ui, title: &str) -> bool {
    let c = colors(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 5.0, c.hover);
    }
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, title, FontId::proportional(14.0), c.text);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    resp.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_correction_in_the_panel_suggests_words() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        (w.last, w.corrected) = ("Залий на гітхаб\nсьогодні".into(), "Залий на \nсьогодні".into());
        w.recent = vec![w.last.clone()];
        // As after "Fix a word".
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique(FIXING), true));
        // As if the word were typed where one was taken out.
        let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let mut events = vec![key(egui::Key::Home, true)];
        events.extend(std::iter::repeat_n(key(egui::Key::ArrowUp, true), 2));
        events.extend([key(egui::Key::End, true), egui::Event::Text("GitHub".into())]);
        for events in [vec![], events] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(LAST)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.panel(ui));
        }
        assert_eq!(w.corrected, "Залий на GitHub\nсьогодні");
        assert_eq!(w.suggested, ["гітхаб = GitHub"]);
        assert!(w.s.words.is_empty()); // nothing without a click
    }

    #[test]
    fn a_text_is_copied_whole() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        let long = "Дуже довгий текст, який не вміститься у два рядки. ".repeat(20);
        w.recent = vec!["Новий".into(), long.clone()];
        (w.last, w.corrected) = ("Новий".into(), "Новий".into());
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        // The buttons are in a column at the right: clicked down it until the older text is taken.
        let copied = (0..400).step_by(6).find_map(|y| {
            let at = pos2(PANEL_WIDTH - 24.0, y as f32);
            let events = vec![egui::Event::PointerMoved(at), button(at, true), button(at, false)];
            let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(PANEL_WIDTH, 600.0));
            let out = ctx.run_ui(egui::RawInput { events, screen_rect: Some(screen), ..Default::default() }, |ui| w.texts_card(ui));
            out.platform_output.commands.iter().find_map(|c| match c {
                egui::OutputCommand::CopyText(t) if *t != "Новий" => Some(t.clone()),
                _ => None,
            })
        });
        assert_eq!(copied, Some(long));
    }

    /// One tip, until it's closed; the next only when the panel is opened again. None before the setup is done.
    #[test]
    fn a_closed_tip_waits_for_the_next_opening() {
        let ctx = egui::Context::default();
        style(&ctx);
        let s = Settings { hands_free: false, tips: Vec::new(), ..settings::get() };
        let mut w = Window::new(Mode::Panel);
        w.take(s);
        let draw = |w: &mut Window| _ = ctx.run_ui(Default::default(), |ui| w.tip_card(ui));
        draw(&mut w);
        assert_eq!(w.tip.unwrap().unwrap().0, Feature::HandsFree);
        w.close_tip(Feature::HandsFree);
        draw(&mut w);
        assert_eq!((w.tip, w.s.tips.as_slice()), (Some(None), &["hands-free".to_string()][..]));
        let mut again = Window::new(Mode::Panel);
        again.take(w.s.clone());
        draw(&mut again);
        assert_ne!(again.tip.unwrap().map(|t| t.0), Some(Feature::HandsFree));
    }

}
