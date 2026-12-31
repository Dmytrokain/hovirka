//! The slang on the Words tab: the ready sets, and one of them opened, with its words and those the user adds to it.

use eframe::egui::{self, Align, Color32, FontId, Frame, Key, Label, Layout, Margin, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::*;
use crate::look::THEMES;
use crate::slang::{SETS, Set};
use crate::tr::{fill, tr};

const FIND: &str = "find a word";
/// More sets than this for one language, and the model can't be told of all their words.
const FEW: usize = 2;

#[derive(Default)]
pub(super) struct SlangPage {
    /// The language whose sets are shown; None for the first of the user's.
    lang: Option<&'static str>,
    pub(super) open: Option<&'static Set>,
    typed: String,
}

impl Window {
    /// The sets of the user's languages, under "Your words".
    pub(super) fn slang(&mut self, ui: &mut Ui) {
        let mut langs: Vec<&'static str> = Vec::new();
        for b in &self.s.binds {
            if let Some(set) = SETS.iter().find(|s| s.lang == b.lang && !langs.contains(&s.lang)) {
                langs.push(set.lang);
            }
        }
        let Some(first) = langs.first() else { return };
        let chosen = self.slang.lang.and_then(|l| langs.iter().position(|x| *x == l)).unwrap_or(0);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(RichText::new(tr("Slang")).heading());
            if langs.len() > 1 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let names: Vec<&str> = langs.iter().map(|l| tr(langs::name(l).unwrap_or(l))).collect();
                    if let Some(i) = segments(ui, &names, chosen) {
                        self.slang.lang = Some(langs[i]);
                    }
                });
            }
        });
        let lang = langs.get(chosen).unwrap_or(first);
        let sets = || SETS.iter().filter(|s| s.lang == *lang);
        card(ui, |ui| {
            for (i, set) in sets().enumerate() {
                if i > 0 {
                    line(ui);
                }
                self.set_row(ui, set);
            }
        });
        caption(ui, tr(if sets().filter(|s| self.s.slang.is_on(s)).count() > FEW {
            "The app listens closely for only about 60 words, yours first. One or two sets at a time work best."
        } else {
            "Ready lists for the way you talk. Open one to see its words, to leave some out or to add yours."
        }));
    }

    fn set_row(&mut self, ui: &mut Ui, set: &'static Set) {
        let c = colors(ui);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        let mut on = self.s.slang.is_on(set);
        if switch(&mut right, &mut on, tr(set.name)) {
            self.s.slang.switch(set, on);
        }
        let room = rect.with_max_x(right.min_rect().left() - 14.0);
        let r = ui.interact(room, ui.scope_id().with(set.id), Sense::click());
        if r.has_focus() {
            ui.painter().rect_stroke(room, 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Inside);
        }
        chevron(ui, pos2(room.right() - 4.0, room.center().y), 1.0, if r.hovered() { c.text } else { c.quiet });
        let mut left = ui.new_child(UiBuilder::new().max_rect(room.with_max_x(room.right() - 18.0)).layout(Layout::top_down(Align::Min)));
        left.spacing_mut().item_spacing.y = 1.0;
        left.add_space(9.0);
        left.label(RichText::new(tr(set.name)).family(bold()));
        left.add(Label::new(RichText::new(set.few(&self.s.slang)).size(12.5).color(c.quiet)).truncate());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, fill("{set}: see its words", &[("set", tr(set.name))])));
        if r.clicked() {
            (self.slang.open, self.slang.typed) = (Some(set), String::new());
        }
    }

    /// One set, in place of the tab.
    pub(super) fn slang_set(&mut self, ui: &mut Ui, set: &'static Set) {
        let c = colors(ui);
        let slang = &mut self.s.slang;
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let (r, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
            let color = accent_text(ui);
            chevron(ui, r.center(), -1.0, color);
            ui.spacing_mut().item_spacing.x = 6.0;
            if link(ui, tr("Words")).clicked() {
                self.slang.open = None;
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(RichText::new(tr(set.name)).font(FontId::new(20.0, bold())));
                let mut about = tr(langs::name(set.lang).unwrap_or(set.lang)).to_string();
                for (n, what) in [(slang.own(set).count(), "{count} of yours"), (slang.missing(set), "{count} left out")] {
                    if n > 0 {
                        about += &format!(" · {}", fill(what, &[("count", &n.to_string())]));
                    }
                }
                quiet(ui, &about);
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(4.0);
                let mut on = slang.is_on(set);
                if switch(ui, &mut on, tr("Use this set")) {
                    slang.switch(set, on);
                }
            });
        });
        let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
        Frame::new().fill(color(THEMES[0].back)).corner_radius(8).inner_margin(Margin::symmetric(18, 15)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut job = egui::text::LayoutJob::default();
            for (part, slang) in set.example(slang) {
                let color = color(if slang { THEMES[0].accent } else { THEMES[0].text });
                job.append(&part, 0.0, egui::TextFormat { font_id: FontId::new(15.0, bold()), color, ..Default::default() });
            }
            ui.add(Label::new(job).wrap());
        });
        if let Some(ways) = set.both_ways() {
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label(tr("Borrowed words"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(i) = segments(ui, &ways, slang.in_latin(set) as usize) {
                            slang.write_latin(set, i == 1);
                        }
                    });
                });
            });
        }
        let typed = &mut self.slang.typed;
        ui.horizontal(|ui| {
            let can = slang.can_add(set, typed);
            let add = ui.painter().layout_no_wrap(tr("Add").into(), egui::TextStyle::Button.resolve(ui.style()), c.text).size().x;
            let width = ui.available_width() - if can { add + 34.0 + ui.spacing().item_spacing.x } else { 0.0 };
            let r = ui.add(field(typed, tr("Find or add a word"), width).id(egui::Id::unique(FIND)));
            let entered = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if (can && accent_button(ui, tr("Add"), true).clicked() || entered) && slang.add(set, typed) {
                typed.clear();
                r.request_focus();
            }
        });
        Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::symmetric(14, 4)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().id_salt(set.id).auto_shrink(false).max_height(480.0).show(ui, |ui| words_of(ui, set, slang, typed.trim()));
        });
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.add_space(4.0);
            quiet(ui, tr(if slang.own(set).next().is_some() { "What you add works while this set is on." } else { "Other forms of a word come with it. Add your own, too." }));
            if slang.missing(set) > 0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if link(ui, tr("Turn all on")).clicked() {
                        slang.all_back(set);
                    }
                });
            }
        });
    }
}

/// The user's words of the set, and then its own, each with a box to leave it out.
fn words_of(ui: &mut Ui, set: &Set, slang: &mut crate::slang::Chosen, find: &str) {
    let c = colors(ui);
    let find = find.to_lowercase();
    let matches = |parts: &[&str]| find.is_empty() || parts.iter().any(|p| p.to_lowercase().contains(&find));
    let mut none = true;
    let own: Vec<String> = slang.own(set).rev().filter(|e| matches(&[e])).map(String::from).collect();
    for entry in own {
        none = false;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
        person(ui, rect.left_center() + vec2(9.0, 0.0), accent_text(ui));
        let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
        if cross(&mut right).on_hover_text(tr("Remove")).clicked() {
            slang.remove(set, &entry);
        }
        let cases = !set.cases(&entry).is_empty();
        texts(ui, rect.with_max_x(rect.right() - 36.0), &entry, tr(if cases { "Yours, with its cases" } else { "Yours" }), c.text);
    }
    let latin = slang.in_latin(set);
    for w in set.words().iter().filter(|w| matches(&[w.word, w.latin, w.meaning])) {
        none = false;
        let on = !slang.left_out(set, w.word);
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
        let tick = Rect::from_center_size(rect.left_center() + vec2(9.0, 0.0), vec2(18.0, 18.0));
        ui.painter().rect(tick, 4.0, if on { accent(ui) } else { c.control }, Stroke::new(1.0, if on { accent(ui) } else { c.quiet }), StrokeKind::Inside);
        if on {
            let at = |x: f32, y: f32| tick.center() + vec2(x, y);
            ui.painter().add(Shape::line(vec![at(-3.8, 0.2), at(-1.3, 2.8), at(3.8, -2.8)], Stroke::new(1.8, Color32::WHITE)));
        }
        if r.has_focus() {
            ui.painter().rect_stroke(tick.expand(2.0), 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
        }
        let shown = w.shown(latin);
        texts(ui, rect, shown, w.meaning, if on { c.text } else { c.quiet });
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, shown));
        if r.clicked() {
            slang.leave_out(set, w.word, on);
        }
    }
    if none {
        ui.add_space(14.0);
        ui.add(Label::new(RichText::new(tr("Not in this set yet. Press Add, or write how it sounds = how to write it.")).color(c.quiet)).wrap());
    }
}

/// A word and what it means, beside its mark.
fn texts(ui: &mut Ui, row: Rect, word: &str, about: &str, color: Color32) {
    let (left, middle) = (row.left() + 30.0, row.left() + 192.0);
    for (from, to, text) in [(left, middle - 12.0, RichText::new(word).family(bold()).color(color)), (middle, row.right(), RichText::new(about).size(12.5).color(colors(ui).quiet))] {
        let place = Rect::from_x_y_ranges(from..=to, row.y_range());
        ui.new_child(UiBuilder::new().max_rect(place).layout(Layout::left_to_right(Align::Center))).add(Label::new(text).truncate());
    }
}

/// An arrow head to the right, or to the left with -1.
fn chevron(ui: &Ui, at: egui::Pos2, way: f32, color: Color32) {
    ui.painter().add(Shape::line(vec![at + vec2(-2.5 * way, -5.0), at + vec2(2.5 * way, 0.0), at + vec2(-2.5 * way, 5.0)], Stroke::new(1.6, color)));
}

/// For what the user added.
fn person(ui: &Ui, at: egui::Pos2, color: Color32) {
    let stroke = Stroke::new(1.6, color);
    ui.painter().circle_stroke(at + vec2(0.0, -3.0), 3.0, stroke);
    let shoulders = (0..=12).map(|i| std::f32::consts::PI * (1.0 + i as f32 / 12.0)).map(|a| at + vec2(a.cos() * 5.5, 7.0 + a.sin() * 5.5)).collect();
    ui.painter().add(Shape::line(shoulders, stroke));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::{Bind, Hotkey};
    use crate::slang::Chosen;

    fn window() -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        let binds = [("en", 0), ("uk", 1)].map(|(lang, n)| Bind { key: Hotkey::first(n).unwrap(), lang: lang.into() });
        w.take(Settings { binds: binds.into(), slang: Chosen::NONE, ..settings::get() });
        (w, ctx)
    }

    fn draw(w: &mut Window, ctx: &egui::Context, events: Vec<egui::Event>) {
        _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.words_tab(ui));
    }

    #[test]
    fn a_word_is_typed_and_added_with_enter() {
        let (mut w, ctx) = window();
        let set = Set::named("uk-it").unwrap();
        w.slang.open = Some(set);
        let enter = |pressed| egui::Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        for text in ["кубер = Kubernetes", "пул-реквест"] {
            for events in [vec![], vec![egui::Event::Text(text.into())], vec![enter(true), enter(false)], vec![]] {
                if w.slang.typed.is_empty() {
                    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(FIND)));
                }
                draw(&mut w, &ctx, events);
            }
        }
        assert!(w.s.slang.own(set).eq(["кубер = Kubernetes"]) && w.s.slang.is_on(set));
        assert_eq!(w.slang.typed, "пул-реквест"); // it's in the set, so it's only found
    }

    #[test]
    fn every_page_can_be_drawn() {
        let (mut w, ctx) = window();
        for open in std::iter::once(None).chain(SETS.iter().map(Some)) {
            w.slang.open = open;
            for find in ["", "зовсім інше"] {
                w.slang.typed = find.into();
                draw(&mut w, &ctx, vec![]);
            }
        }
        // Without a language that has sets there is nothing to choose from.
        w.slang.open = None;
        w.s.binds.clear();
        draw(&mut w, &ctx, vec![]);
    }
}
