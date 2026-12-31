//! The settings: the tabs, which are always in sight, and under them the chosen one, which scrolls.

use eframe::egui::{self, FontId, Frame, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use super::*;
use crate::tr::tr;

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
            let title = tr(title);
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

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, Rect, Shape};

    use super::*;
    use crate::keys::{Bind, Hotkey};
    use crate::slang::{Chosen, SETS};
    use crate::tr::{self, Ui as Lang};

    const SIZE: egui::Vec2 = vec2(600.0, 3000.0);

    /// Draws a part of the window in Ukrainian, as high as it gets. Every text on it, and where it is.
    fn texts(w: &mut Window, ctx: &egui::Context, part: fn(&mut Window, &mut Ui)) -> Vec<(Rect, String, bool)> {
        fn gather(s: &Shape, clip: Rect, out: &mut Vec<(Rect, String, bool)>) {
            match s {
                Shape::Vec(all) => all.iter().for_each(|s| gather(s, clip, out)),
                // Where the letters are: a text that goes on in another's line has a box from the line's start.
                Shape::Text(t) => out.extend(t.galley.rows.iter().map(|r| r.row.visuals.mesh_bounds.translate(t.pos.to_vec2() + r.pos.to_vec2())).filter(|r| clip.intersects(*r)).map(|r| (r, t.galley.text().into(), t.galley.elided))),
                _ => {}
            }
        }
        tr::set(Lang::Ukrainian);
        let mut out = Vec::new();
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), ..Default::default() };
            let mut right = 0.0;
            let frame = ctx.run_ui(input, |ui| {
                Frame::new().inner_margin(Margin::symmetric(24, 6)).show(ui, |ui| part(w, ui));
                right = ui.min_rect().right();
            });
            assert!(right <= SIZE.x + 0.5, "too wide: {right}");
            out.clear();
            frame.shapes.iter().for_each(|s| gather(&s.shape, s.clip_rect, &mut out));
        }
        out
    }

    fn window(mode: Mode, s: Settings) -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(mode);
        w.take(s);
        (w.mics, w.problem) = (Vec::new(), None);
        (w, ctx)
    }

    /// Nothing is cut off or on top of something else, and only names are left in Latin letters.
    fn check(what: &str, found: Vec<(Rect, String, bool)>, names: &[&str]) {
        const NAMES: &[&str] = &[
            "Hovirka", "Claude", "GPT", "OpenAI", "Anthropic", "Ollama", "API", "GitHub", "English", "Ctrl", "Alt", "Shift", "Win", "Cmd", "Option", "Control",
            "Right", "Left", "Space", "Numpad", "Esc", "Aa", "S", "M", "L", "XL", "sk", "ant", "platform", "claude", "openai", "com", "http", "localhost", "v", "llama",
        ];
        assert!(!found.is_empty(), "{what}: nothing drawn");
        for (i, (rect, text, elided)) in found.iter().enumerate() {
            assert!(!elided, "{what}: cut off: {text:?}");
            assert!(rect.left() >= 0.0 && rect.right() <= SIZE.x, "{what}: outside: {text:?}");
            for (other, under, _) in &found[i + 1..] {
                assert!(!rect.shrink(1.0).intersects(other.shrink(1.0)), "{what}: {text:?} is over {under:?}");
            }
            for word in text.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty()) {
                assert!(NAMES.contains(&word) || names.contains(&word), "{what}: {word:?} in {text:?}");
            }
        }
    }

    /// Two languages with the longest names, and keys of a combination.
    fn long() -> Settings {
        let key = |code: &str| Hotkey { with: 3, code: Hotkey::named(code).unwrap().code };
        let binds = [("uz-ru", "Numpad 0"), ("ar-MR", "Numpad 1")].map(|(lang, k)| Bind { key: key(k), lang: lang.into() });
        Settings { binds: binds.into(), undo_key: Some(key("Numpad 2")), styles: Vec::new(), name: "Jarvis".into(), heard: Vec::new(), cloud: true, ui: Some(Lang::Ukrainian), ..settings::get() }
    }

    // On macOS these windows are SwiftUI ones, and the longer names of its keys have no room here.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_tabs_fit_in_ukrainian() {
        let (mut w, ctx) = window(Mode::Panel, long());
        check("the tabs", texts(&mut w, &ctx, |w, ui| w.tab_bar(ui)), &[]);
        check("languages", texts(&mut w, &ctx, Window::languages_tab), &[]);
        for slot in [Slot::Undo, w.s.user_of(w.s.binds[1].key, Slot::Undo).unwrap()] {
            w.note = Some((Slot::Lang(0), Note::Taken(w.s.binds[1].key, slot)));
            check("a taken key", texts(&mut w, &ctx, Window::languages_tab), &[]);
        }
        check("dictation", texts(&mut w, &ctx, Window::dictation_tab), &[]);
        check("look", texts(&mut w, &ctx, Window::look_tab), &[]);
        for (i, service) in crate::cloud::Service::ALL.into_iter().enumerate() {
            w.s.service = service;
            w.keys[i].saved = Some(service == crate::cloud::Service::Gpt);
            check("ai", texts(&mut w, &ctx, Window::ai_tab), &["Jarvis"]);
        }
        w.styles = Styles::of(&["for customers = short".into()]);
        check("a style", texts(&mut w, &ctx, Window::ai_tab), &["Jarvis", "for", "customers", "short"]);
    }

    #[test]
    fn the_slang_fits_in_ukrainian() {
        let binds = [("uk", 0), ("en", 1)].map(|(lang, n)| Bind { key: Hotkey::first(n).unwrap(), lang: lang.into() });
        let (mut w, ctx) = window(Mode::Panel, Settings { binds: binds.into(), slang: Chosen::NONE, ..long() });
        // The sets' own words may be in any letters.
        for set in SETS.iter().filter(|s| s.lang == "uk") {
            let own: Vec<String> = set.words().iter().map(|w| format!("{} {} {}", w.word, w.latin, w.meaning)).chain(set.example(&w.s.slang).into_iter().map(|p| p.0)).collect();
            let names: Vec<&str> = own.iter().flat_map(|t| t.split(|c: char| !c.is_ascii_alphabetic())).collect();
            let few: Vec<&str> = SETS.iter().flat_map(|s| s.words()).flat_map(|w| w.word.split(|c: char| !c.is_ascii_alphabetic())).collect();
            w.slang.open = None;
            let list: Vec<_> = texts(&mut w, &ctx, Window::slang).into_iter().filter(|t| !(t.2 && t.1.contains(", "))).collect(); // a few words, as many as fit
            check("the sets", list, &few);
            w.slang.open = Some(set);
            // A meaning may be longer than its room, in either language.
            let page = texts(&mut w, &ctx, |w, ui| w.slang_set(ui, w.slang.open.unwrap()));
            check(set.id, page.into_iter().filter(|t| !t.2).collect(), &names);
        }
    }

    // On macOS these windows are SwiftUI ones, and the longer names of its keys have no room here.
    #[cfg(not(target_os = "macos"))]
    #[test]
    fn the_setup_fits_in_ukrainian() {
        let (mut w, ctx) = window(Mode::Setup, long());
        for step in [1, 2] {
            for tried in ["", "Так"] {
                (w.step, w.try_text) = (step, tried.into());
                check("setup", texts(&mut w, &ctx, Window::setup), &[]);
            }
        }
    }

    #[test]
    fn a_language_is_found_by_either_name() {
        let (mut w, ctx) = window(Mode::Panel, Settings { binds: Vec::new(), ..long() });
        let list = |w: &mut Window, ui: &mut Ui| _ = w.language_list(ui);
        for search in ["german", "Німецьк"] {
            w.search = search.into();
            let found = texts(&mut w, &ctx, list);
            assert!(found.iter().any(|t| t.1 == "Німецька"), "{search}");
        }
        // І comes after И, not at the end as its code would put it.
        w.search = String::new();
        let shown: Vec<String> = texts(&mut w, &ctx, list).into_iter().map(|t| t.1).collect();
        let at = |name: &str| shown.iter().position(|t| t == name);
        assert!(at("Азербайджанська") < at("Албанська"));
        assert!(at("Амхарська") < at("Арабська"));
    }
}
