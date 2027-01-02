//! The rules for programs: each with a button for every rule, and a list of the open ones to choose another from.

use std::sync::Mutex;

use eframe::egui::{Popup, PopupCloseBehavior};

use super::*;
use crate::platform;
use crate::text::rules;

/// The box for a program's name.
pub(super) const APP: &str = "program name";
/// What the section keeps while it's shown.
pub(super) const CHOOSING: &str = "choosing a program";
/// Programs go by another name on each system.
// not translated:
const PROGRAM: &str = if cfg!(windows) {
    "telegram"
} else if cfg!(target_os = "macos") {
    "Telegram"
} else {
    "TelegramDesktop"
};

/// The programs to choose from, once they're known, what is typed to find one, and whether its name is typed instead.
#[derive(Clone, Default)]
pub(super) struct Programs {
    pub(super) open: Arc<Mutex<Option<Vec<String>>>>,
    pub(super) search: String,
    pub(super) by_name: bool,
}

impl Window {
    pub(in crate::settings_window) fn rule_rows(&mut self, ui: &mut Ui) {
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
    pub(super) fn app_list(&mut self, ui: &mut Ui, programs: &mut Programs) {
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
