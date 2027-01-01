//! A conversation to read: its words and who said them, corrected and named by clicking, copied, saved or deleted.

use std::rc::Rc;
use std::time::{Duration, Instant};

use eframe::egui::{self, Align, CornerRadius, FontId, Id, Key, Label, Layout, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, vec2};

use super::parts::side;
use super::{Tab, TalkWindow, View, footed, icons, trouble};
use crate::settings::one_line;
use crate::settings_window::{accent, accent_button, bold, card, colors, field, link, quiet, row, spark};
use crate::talk::store::{Change, Talk};
use crate::talk::{Who, time};
use crate::tr::tr;

/// How long a button says that the text was copied.
const COPIED: Duration = Duration::from_secs(2);

/// What is being typed over.
enum What {
    /// A line, found again by its side and time: an earlier one may be written meanwhile, which moves it. And whether
    /// it's a tidied one.
    Line(Who, f32, bool),
    Title,
    /// Both sides' names: me, the others.
    Names,
}

pub(super) struct Edit {
    id: String,
    what: What,
    text: [String; 2],
    /// As the boxes were when they opened, so that only what was changed is written.
    was: [String; 2],
    focused: bool,
}

impl Edit {
    fn new(id: &str, what: What, text: [String; 2]) -> Edit {
        Edit { id: id.into(), what, was: text.clone(), text, focused: false }
    }
}

/// The two boxes' own ids, so that they keep the focus as lines move.
fn box_id(n: usize) -> Id {
    Id::unique(("talk edit", n))
}

/// A ring around what the keyboard is on.
pub(super) fn ring(ui: &Ui, r: &Response) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(2.0), 4.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
    }
}

/// Asks before what can't be undone: whether it's to be done, once that is clicked.
pub(super) fn sure(ui: &mut Ui, question: &str, yes: &str) -> Option<bool> {
    let mut answer = None;
    card(ui, |ui| {
        row(ui, |ui| {
            // From the right, so that a long question gets the room that is left.
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, yes, true).clicked() {
                    answer = Some(true);
                }
                if ui.button(tr("Keep it")).clicked() {
                    answer = Some(false);
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(Label::new(question).wrap()));
            });
        });
    });
    answer
}

/// Text that opens a box to type over it.
fn clickable(ui: &mut Ui, text: RichText) -> bool {
    let r = ui.add(Label::new(text).wrap().sense(Sense::click())).on_hover_cursor(egui::CursorIcon::Text);
    ring(ui, &r);
    r.clicked()
}

impl TalkWindow {
    /// Writes what was typed, if it changed anything. The file is read again first, as the app may have added to it.
    pub(super) fn commit(&mut self) {
        let Some(e) = self.edit.take() else { return };
        let Some(talk) = self.store.read(&e.id) else { return };
        let typed = |n: usize| one_line(&e.text[n]);
        match e.what {
            What::Line(who, from, tidied) => {
                let place = talk.place(tidied, who, from, &e.was[0]);
                if let Some(n) = place.filter(|_| !typed(0).is_empty() && e.text[0] != e.was[0]) {
                    self.add(&e.id, &if tidied { Change::FixTidied(n, typed(0)) } else { Change::Fix(n, typed(0)) });
                }
            }
            What::Title => {
                if !typed(0).is_empty() && e.text[0] != e.was[0] {
                    self.add(&e.id, &Change::Title(typed(0)));
                }
            }
            // An emptied name goes back to the usual one.
            What::Names => {
                for (n, who) in [(0, Who::Me), (1, Who::Others)] {
                    if e.text[n] != e.was[n] {
                        self.add(&e.id, &Change::Name(who, typed(n)));
                    }
                }
            }
        }
    }

    fn type_over(&mut self, edit: Edit) {
        self.commit();
        self.edit = Some(edit);
    }

    /// Opens the box on the first frame, and ends the typing: Enter or a click elsewhere keeps it, Esc doesn't.
    fn typing(&mut self, ui: &Ui, boxes: &[Response], first: usize) {
        let Some(e) = &mut self.edit else { return };
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            self.edit = None;
        } else if ui.input(|i| i.key_pressed(Key::Enter)) && boxes.iter().any(|r| r.lost_focus()) {
            self.commit();
        } else if !e.focused {
            boxes[first].request_focus();
            e.focused = true;
        } else if !ui.input(|i| i.pointer.any_down()) && !ui.memory(|m| boxes.iter().any(|r| m.has_focus(r.id))) {
            self.commit();
        }
    }

    pub(super) fn saved(&mut self, ui: &mut Ui, talk: &Rc<Talk>) {
        self.header(ui, talk);
        if self.deleting {
            self.confirm(ui, &talk.id);
        }
        self.tabs(ui);
        // What the app said went wrong as it ended.
        if self.now.id == talk.id {
            trouble(ui, &self.now.problem);
        }
        if let Some(e) = &self.problem {
            trouble(ui, e);
        }
        if self.tab == Tab::Summary {
            return self.summary(ui, talk);
        }
        if talk.lines.is_empty() {
            ui.label(tr("No words were heard in this conversation. Check the microphone and the computer’s sound before the next one."));
            return;
        }
        self.who_spoke(ui, talk);
        self.tidy_row(ui, talk);
        footed(ui, tr("A word was heard wrong? Click it to correct it."), |ui| {
            ScrollArea::vertical().id_salt(("text", &talk.id)).auto_shrink(false).show(ui, |ui| self.lines(ui, talk));
        });
    }

    fn header(&mut self, ui: &mut Ui, talk: &Talk) {
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 32.0), Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if !self.deleting && ui.button(tr("Delete")).clicked() {
                self.commit();
                self.deleting = true;
            }
            if ui.button(tr("Save as…")).clicked() && self.real {
                self.save_as(ui.ctx(), talk);
            }
            let copied = self.copied.and_then(|at| COPIED.checked_sub(at.elapsed()));
            if let Some(left) = copied {
                ui.ctx().request_repaint_after(left);
            }
            if ui.button(tr(if copied.is_some() { "Copied" } else { "Copy" })).clicked() {
                self.commit();
                self.copied = Some(Instant::now());
                // With what was just typed.
                let now = self.store.read(&talk.id);
                let now = now.as_ref().unwrap_or(talk);
                let text = match self.tab {
                    Tab::Summary if now.summary.is_some() => now.summary_text(),
                    _ if self.original => now.text(),
                    _ => now.tidied_text(),
                };
                ui.ctx().copy_text(text);
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.title(ui, talk));
        });
        self.saved_to(ui);
    }

    fn title(&mut self, ui: &mut Ui, talk: &Talk) {
        let usual = tr("Conversation");
        match &mut self.edit {
            Some(e) if matches!(e.what, What::Title) && e.id == talk.id => {
                let width = ui.available_width() - 20.0;
                let r = ui.add(field(&mut e.text[0], usual, width).id(box_id(0)));
                self.typing(ui, &[r], 0);
            }
            _ => {
                let title = if talk.title.is_empty() { usual } else { &talk.title };
                let heading = Label::new(RichText::new(title).size(18.0).family(bold())).truncate().sense(Sense::click());
                // With room for the pencil after it.
                let width = (ui.available_width() - 30.0).max(0.0);
                let r = ui.scope(|ui| {
                    ui.set_max_width(width);
                    ui.add(heading)
                });
                let r = r.inner.on_hover_cursor(egui::CursorIcon::Text);
                ring(ui, &r);
                let pencil = icons::pencil(ui, tr("Rename"));
                ring(ui, &pencil);
                if r.clicked() || pencil.clicked() {
                    self.type_over(Edit::new(&talk.id, What::Title, [talk.title.clone(), String::new()]));
                }
            }
        }
    }

    fn confirm(&mut self, ui: &mut Ui, id: &str) {
        match sure(ui, tr("Delete this conversation for good?"), tr("Delete it")) {
            Some(true) if !self.recording(id) => {
                self.problem = self.store.delete(id).err();
                if self.problem.is_none() {
                    self.edit = None;
                    self.go(View::New);
                    self.entries.forget();
                }
            }
            Some(false) => self.deleting = false,
            _ => {}
        }
    }

    /// The tabs in one control; the summary's says already that AI makes it.
    fn tabs(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let layout = |ui: &Ui, text: &str, size: f32| ui.painter().layout_no_wrap(text.into(), FontId::proportional(size), egui::Color32::PLACEHOLDER);
        let ai = layout(ui, tr("AI"), 12.0);
        let names = [layout(ui, tr("Conversation"), 13.0), layout(ui, tr("Summary"), 13.0)];
        let widths = [names[0].size().x + 26.0, names[1].size().x + ai.size().x + 26.0 + 34.0];
        let (all, whole) = ui.allocate_exact_size(vec2(widths[0] + widths[1] + 4.0, 32.0), Sense::hover());
        ui.painter().rect(all, 6.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
        let mut left = all.left() + 2.0;
        let mut chosen = None;
        for (i, (text, tab)) in names.into_iter().zip([Tab::Text, Tab::Summary]).enumerate() {
            let part = egui::Rect::from_min_size(egui::pos2(left, all.top() + 2.0), vec2(widths[i], 28.0));
            left = part.right();
            let r = ui.interact(part, whole.id.with(i), Sense::click());
            let on = self.tab == tab;
            if on || r.hovered() {
                ui.painter().rect_filled(part, 4.0, if on { accent(ui) } else { c.hover });
            }
            if r.has_focus() {
                ui.painter().rect_stroke(part, 4.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
            }
            let color = if on { egui::Color32::WHITE } else { c.text };
            let at = egui::pos2(part.left() + 13.0, part.center().y - text.size().y / 2.0);
            let end = at.x + text.size().x;
            ui.painter().galley(at, text, color);
            if tab == Tab::Summary {
                let chip = egui::Rect::from_min_size(egui::pos2(end + 7.0, part.center().y - 9.0), vec2(ai.size().x + 27.0, 18.0));
                let ink = if on { egui::Color32::WHITE } else { side(ui, Who::Others) };
                ui.painter().rect_filled(chip, CornerRadius::same(9), ink.gamma_multiply(0.18));
                spark(ui.painter(), egui::pos2(chip.left() + 12.0, chip.center().y), ink);
                ui.painter().galley(egui::pos2(chip.left() + 20.0, chip.center().y - ai.size().y / 2.0), ai.clone(), ink);
            }
            let label = if tab == Tab::Summary { format!("{} ({})", tr("Summary"), tr("AI")) } else { tr("Conversation").into() };
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &label));
            if r.clicked() {
                chosen = Some(tab);
            }
        }
        if let Some(tab) = chosen {
            self.commit();
            (self.tab, self.copied, self.redoing) = (tab, None, false);
        }
    }

    fn who_spoke(&mut self, ui: &mut Ui, talk: &Talk) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            quiet(ui, tr("Who spoke:"));
            match &mut self.edit {
                Some(e) if matches!(e.what, What::Names) && e.id == talk.id => {
                    let [me, others] = &mut e.text;
                    let a = ui.add(field(me, tr("Me"), 130.0).id(box_id(0)));
                    let b = ui.add(field(others, tr("Others"), 130.0).id(box_id(1)));
                    // The others' name is the one more often given.
                    self.typing(ui, &[a, b], 1);
                }
                _ => {
                    for (i, who) in [Who::Me, Who::Others].into_iter().enumerate() {
                        if i > 0 {
                            quiet(ui, "·");
                        }
                        let color = side(ui, who);
                        ui.label(RichText::new(talk.name(who)).color(color).family(bold()));
                    }
                    if link(ui, tr("Change a name")).clicked() {
                        self.type_over(Edit::new(&talk.id, What::Names, [talk.me.clone(), talk.others.clone()]));
                    }
                }
            }
        });
    }

    /// The words, each with its time and who said it.
    pub(super) fn lines(&mut self, ui: &mut Ui, talk: &Talk) {
        ui.spacing_mut().item_spacing.y = 10.0;
        let jump = self.jump.take();
        // While it's being recorded, nothing is tidied yet.
        let (lines, tidied) = match &talk.tidy {
            Some(t) if !self.original => (&t.lines, true),
            _ => (&talk.lines, false),
        };
        // The words at the asked time: a tidied line may have begun earlier.
        let at = jump.and_then(|at| lines.iter().map(|l| l.from).filter(|&from| from <= at).max_by(f32::total_cmp).or(lines.first().map(|l| l.from)));
        if at.is_some() {
            self.marked = at;
        }
        let typed = match &self.edit {
            Some(Edit { id, what: What::Line(who, from, of), .. }) if *id == talk.id && *of == tidied => Some((*who, *from)),
            _ => None,
        };
        let mut boxed = false;
        for l in lines {
            let background = ui.painter().add(egui::Shape::Noop);
            let row = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let cell = |ui: &mut Ui, width: f32, text: RichText| {
                    ui.allocate_ui_with_layout(vec2(width, 20.0), Layout::left_to_right(Align::Min), |ui| {
                        ui.set_min_width(width);
                        ui.add(Label::new(text).truncate());
                    });
                };
                let c = colors(ui);
                cell(ui, 56.0, RichText::new(time(l.from)).size(12.5).color(c.quiet));
                let color = side(ui, l.who);
                cell(ui, 70.0, RichText::new(talk.name(l.who)).color(color).family(bold()));
                ui.vertical(|ui| {
                    if !boxed && typed == Some((l.who, l.from)) {
                        boxed = true;
                        let width = ui.available_width() - 20.0;
                        if let Some(e) = &mut self.edit {
                            let r = ui.add(field(&mut e.text[0], "", width).id(box_id(0)));
                            self.typing(ui, &[r], 0);
                        }
                    } else if clickable(ui, RichText::new(&l.text)) {
                        self.type_over(Edit::new(&talk.id, What::Line(l.who, l.from, tidied), [l.text.clone(), String::new()]));
                    }
                });
            });
            if self.marked == Some(l.from) {
                let fill = accent(ui).gamma_multiply(0.18);
                ui.painter().set(background, egui::Shape::rect_filled(row.response.rect.expand(2.0), 4.0, fill));
                if at.is_some() {
                    row.response.scroll_to_me(Some(Align::Center));
                }
            }
        }
        // Gone meanwhile, as when another window deleted it.
        if typed.is_some() && !boxed {
            self.edit = None;
        }
    }
}
