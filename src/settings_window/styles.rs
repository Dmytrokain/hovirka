//! The user's own styles, on the AI tab: the list, one being edited, and a try of it on an example.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense, TextWrapMode, Ui, WidgetText, vec2};

use super::*;
use crate::cloud::{self, Service, Target};
use crate::look::THEMES;
use crate::text::ask::{self, EXAMPLE};
use crate::tr::{fill, tr};

/// A style as it is in the boxes.
#[derive(Default)]
struct Draft {
    name: String,
    how: String,
    /// Its entry in the settings, as it last was one that could be used. None for a new one that can't yet.
    kept: Option<String>,
}

impl Draft {
    fn of(entry: &str) -> Draft {
        let (name, how) = entry.split_once('=').unwrap_or((entry, ""));
        Draft { name: name.trim().into(), how: how.trim().into(), kept: Some(entry.into()) }
    }

    /// Makes what is in the boxes the entry, if it can be used.
    fn keep(&mut self) {
        if ask::style_error(&self.name, &self.how).is_none() {
            // One line each, as the settings file has them.
            self.kept = Some(format!("{} = {}", tidy(&self.name), tidy(&self.how)));
        }
    }
}

/// An example being rewritten, or what came of it.
struct Tried {
    /// The name and the explanation it was asked with: an answer about others isn't shown.
    of: (String, String),
    waiting: Option<Receiver<Result<String, String>>>,
    answer: Option<Result<String, String>>,
}

#[derive(Default)]
pub(super) struct Styles {
    drafts: Vec<Draft>,
    selected: usize,
    tried: Option<Tried>,
}

impl Styles {
    pub(super) fn of(entries: &[String]) -> Styles {
        Styles { drafts: entries.iter().map(|e| Draft::of(e)).collect(), ..Styles::default() }
    }

    /// As `Settings::styles`.
    pub(super) fn entries(&self) -> Vec<String> {
        self.drafts.iter().filter_map(|d| d.kept.clone()).collect()
    }

    fn hear(&mut self) {
        let Some(t) = &mut self.tried else { return };
        let Some(waiting) = &t.waiting else { return };
        let answer = match waiting.try_recv() {
            Ok(a) => a,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(tr("no answer").into()),
        };
        (t.waiting, t.answer) = (None, Some(answer));
    }
}

/// One line of the list: the name, and after it how it's written. True if clicked.
fn entry(ui: &mut Ui, name: &str, how: &str, chosen: bool) -> bool {
    let c = colors(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
    if resp.hovered() || resp.has_focus() {
        ui.painter().rect_filled(r, 5.0, c.hover);
    }
    let color = if chosen { accent_text(ui) } else { c.text };
    let galley = |ui: &Ui, text: RichText, width: f32| WidgetText::from(text).into_galley(ui, Some(TextWrapMode::Truncate), width, egui::TextStyle::Body);
    let left = galley(ui, RichText::new(name).family(bold()).color(color), r.width() * 0.45);
    let right = galley(ui, RichText::new(how).size(12.5).color(c.quiet), r.width() - left.size().x - 16.0);
    ui.painter().galley(egui::pos2(r.left(), r.center().y - left.size().y / 2.0), left, color);
    ui.painter().galley(egui::pos2(r.right() - right.size().x, r.center().y - right.size().y / 2.0), right, c.quiet);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, chosen, name));
    resp.clicked()
}

impl Window {
    /// What is missing before a style can be tried, if something is.
    fn untryable(&self) -> Option<&'static str> {
        let service = self.s.service;
        if !self.s.cloud {
            Some("Switch on rewriting with AI above to try it.")
        } else if service == Service::Server {
            Target::of(&self.s).url().is_err().then_some("Give your server’s address and model above to try it.")
        } else {
            (self.keys[service as usize].saved != Some(true)).then_some("Save your API key above to try it.")
        }
    }

    /// Has the chosen service rewrite the example in the style of this name, as a dictation would.
    fn try_style(&mut self, name: String, how: String, ctx: &egui::Context) {
        let (tx, rx) = channel();
        let to = Target::of(&self.s);
        let request = ask::in_style(&name, &how);
        self.styles.tried = Some(Tried { of: (name, how), waiting: Some(rx), answer: None });
        let ctx = ctx.clone();
        // The example as it's shown.
        let example = tr(EXAMPLE).to_string();
        std::thread::spawn(move || {
            _ = tx.send(cloud::ask(&to, &example, &request));
            ctx.request_repaint();
        });
    }

    pub(super) fn styles_section(&mut self, ui: &mut Ui) {
        self.styles.hear();
        section(ui, tr("Your styles"));
        card(ui, |ui| {
            let selected = self.styles.selected;
            let mut clicked = None;
            for (i, d) in self.styles.drafts.iter().enumerate() {
                let name = if d.name.trim().is_empty() { tr("New style") } else { &d.name };
                if entry(ui, &tidy(name), &tidy(&d.how), i == selected) {
                    clicked = Some(i);
                }
                line(ui);
            }
            if let Some(i) = clicked {
                self.styles.selected = i;
            }
            row(ui, |ui| {
                if link(ui, tr("+  Add a style")).clicked() {
                    self.styles.selected = self.styles.drafts.len();
                    self.styles.drafts.push(Draft::default());
                }
            });
        });
        self.style_editor(ui);
        caption(ui, tr("Say the name of a style after “Hovirka”. Works in every language: name it the way you’d say it."));
        self.s.styles = self.styles.entries();
    }

    fn style_editor(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let i = self.styles.selected;
        let untryable = self.untryable();
        let tried = self.styles.tried.as_ref();
        let waiting = tried.is_some_and(|t| t.waiting.is_some());
        let Some(d) = self.styles.drafts.get_mut(i) else { return };
        let error = ask::style_error(&d.name, &d.how);
        let (mut remove, mut start) = (false, false);
        // As wide for both, so that the boxes are in line.
        let font = egui::TextStyle::Body.resolve(ui.style());
        let wide = [tr("When I say"), tr("Write it")].map(|t| ui.painter().layout_no_wrap(t.into(), font.clone(), c.text).size().x);
        let wide = wide[0].max(wide[1]).max(80.0);
        let label = |ui: &mut Ui, text: &str| {
            let (r, resp) = ui.allocate_exact_size(vec2(wide, 32.0), Sense::hover());
            ui.painter().text(r.left_center(), egui::Align2::LEFT_CENTER, text, egui::TextStyle::Body.resolve(ui.style()), c.text);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
        };
        ui.add_space(4.0);
        card(ui, |ui| {
            row(ui, |ui| {
                label(ui, tr("When I say"));
                let width = ui.available_width();
                if ui.add(field(&mut d.name, tr("for customers"), width).id(egui::Id::unique("style name"))).changed() {
                    d.keep();
                }
            });
            ui.add_space(4.0);
            ui.horizontal_top(|ui| {
                label(ui, tr("Write it"));
                let edit = egui::TextEdit::multiline(&mut d.how).id(egui::Id::unique("style how")).desired_rows(3).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 7)).hint_text(tr("Politely and short. Keep names and dates."));
                if ScrollArea::vertical().id_salt("style how").max_height(96.0).show(ui, |ui| ui.add(edit)).inner.changed() {
                    d.keep();
                }
            });
            row(ui, |ui| {
                remove = link(ui, tr("Remove")).clicked();
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    start = accent_button(ui, tr("Try it"), error.is_none() && untryable.is_none() && !waiting).clicked();
                });
            });
            // A new one isn't scolded before anything is typed.
            let note = error.filter(|_| !(d.name.is_empty() && d.how.is_empty())).map(|e| (format!("{}.", tr(e)), c.bad)).or_else(|| untryable.map(|u| (tr(u).to_string(), c.quiet)));
            if let Some((note, color)) = note {
                ui.add(egui::Label::new(RichText::new(note).size(12.5).color(color)).wrap());
                ui.add_space(8.0);
            }
        });
        let now = (d.name.clone(), d.how.clone());
        if remove {
            self.styles.drafts.remove(i);
            (self.styles.selected, self.styles.tried) = (i.saturating_sub(1), None);
            return;
        }
        if start && self.real {
            self.try_style(now.0.clone(), now.1.clone(), ui.ctx());
        }
        self.style_example(ui, &now);
    }

    /// The example, and under it what the service made of it.
    fn style_example(&mut self, ui: &mut Ui, now: &(String, String)) {
        let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        let night = &THEMES[0];
        ui.add_space(4.0);
        Frame::new().fill(color(night.back)).corner_radius(8).inner_margin(Margin::same(18)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let name = if now.0.trim().is_empty() { "…".into() } else { tidy(&now.0) };
            let mut job = egui::text::LayoutJob::default();
            let text = |c| egui::TextFormat { font_id: FontId::new(14.0, bold()), color: color(c), ..Default::default() };
            job.append(&format!("{} ", tr(EXAMPLE)), 0.0, text(night.text));
            job.append(&format!("Hovirka, {name}"), 0.0, text(night.accent)); // not translated
            ui.add(egui::Label::new(job).wrap());
            let Some(t) = self.styles.tried.as_ref().filter(|t| t.of == *now) else { return };
            ui.add_space(10.0);
            Frame::new().fill(color(night.text)).corner_radius(8).inner_margin(Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let (answer, ink) = match &t.answer {
                    None => (tr("Rewriting…").into(), LIGHT.quiet),
                    Some(Ok(a)) => (a.clone(), LIGHT.text),
                    Some(Err(e)) => (fill("Not rewritten: {error}", &[("error", e)]), LIGHT.bad),
                };
                ScrollArea::vertical().id_salt("answer").max_height(120.0).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(answer).color(ink)).wrap().selectable(true));
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{self, Settings};

    fn window(styles: &[&str], cloud: bool) -> Window {
        let mut w = Window::new(Mode::Panel);
        w.take(Settings { styles: styles.iter().map(|s| s.to_string()).collect(), cloud, service: Service::Claude, ..settings::get() });
        w
    }

    #[test]
    fn only_a_usable_style_is_saved() {
        let mut w = window(&["as a list = One point per line."], true);
        assert_eq!(w.styles.entries(), w.s.styles);
        w.styles.drafts.push(Draft::default());
        let d = &mut w.styles.drafts[1];
        (d.name, d.how) = ("a=b".into(), "Short.".into());
        d.keep();
        assert_eq!(w.styles.entries().len(), 1);
        // Lines typed in the box become one in the settings.
        let d = &mut w.styles.drafts[1];
        (d.name, d.how) = (" for  customers ".into(), "Politely.\nShort.".into());
        d.keep();
        assert_eq!(w.styles.entries()[1], "for customers = Politely. Short.");
        // A name being retyped keeps the style as it was.
        let d = &mut w.styles.drafts[0];
        d.name.clear();
        d.keep();
        assert_eq!(w.styles.entries()[0], "as a list = One point per line.");
    }

    #[test]
    fn a_style_is_tried_only_with_a_service_to_ask() {
        let mut w = window(&[], false);
        assert_eq!(w.untryable(), Some("Switch on rewriting with AI above to try it."));
        w.s.cloud = true;
        assert_eq!(w.untryable(), Some("Save your API key above to try it."));
        w.keys[Service::Claude as usize].saved = Some(true);
        assert_eq!(w.untryable(), None);
        w.s.service = Service::Server;
        assert!(w.untryable().is_some());
        (w.s.server, w.s.model) = ("localhost:1234".into(), "m".into());
        assert_eq!(w.untryable(), None);
    }

    #[test]
    fn an_answer_is_shown_with_the_style_it_is_about() {
        let mut w = window(&["as a list = One point per line."], true);
        let (tx, rx) = channel();
        w.styles.tried = Some(Tried { of: ("as a list".into(), "One point per line.".into()), waiting: Some(rx), answer: None });
        _ = tx.send(Ok("- Friday".into()));
        w.styles.hear();
        assert!(w.styles.tried.as_ref().is_some_and(|t| t.waiting.is_none() && t.answer == Some(Ok("- Friday".into()))));
    }
}
