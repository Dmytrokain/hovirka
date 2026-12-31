//! The settings: the menu at the side, and beside it the chosen section, which scrolls.

use eframe::egui::{self, Align, FontId, Frame, Layout, Margin, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::*;
use crate::tr::tr;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(super) enum Tab {
    #[default]
    Languages,
    Dictation,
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
    pub(super) const ALL: [(Tab, &str, &str); 9] = [
        (Tab::Languages, "Languages", "languages"),
        (Tab::Dictation, "Dictation", "dictation"),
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
        // Each scrolls by itself.
        ScrollArea::vertical().id_salt(("tab", self.tab as u8, self.slang.open.map(|s| s.id))).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin { left: 24, right: 24, top: 8, bottom: 20 }).show(ui, |ui| {
                if let Some(p) = &self.problem {
                    ui.add(egui::Label::new(RichText::new(p).color(colors(ui).bad)).wrap());
                }
                match self.tab {
                    Tab::Languages => self.languages_tab(ui),
                    Tab::Dictation => self.dictation_tab(ui),
                    Tab::Words => self.words_tab(ui),
                    Tab::Slang => self.slang_tab(ui),
                    Tab::Snippets => self.snippet_rows(ui),
                    Tab::Apps => self.rule_rows(ui),
                    Tab::Ai => self.ai_tab(ui),
                    Tab::Look => self.look_tab(ui),
                    Tab::Help => self.help_tab(ui),
                }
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
            for (i, (tab, title, _)) in Tab::ALL.into_iter().enumerate() {
                if let Some(group) = tab.group() {
                    ui.add_space(8.0);
                    let heading = RichText::new(tr(group)).size(11.0).family(bold()).color(c.quiet);
                    Frame::new().inner_margin(Margin { left: 10, right: 0, top: 0, bottom: 2 }).show(ui, |ui| ui.label(heading));
                }
                let on = self.tab == tab;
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

    /// To a section from its start: an opened set of slang is closed.
    fn go(&mut self, tab: Tab) {
        self.tab = tab;
        self.slang.open = None;
    }
}

fn tab_icon(tab: Tab) -> Icon {
    match tab {
        Tab::Languages => Icon::Globe,
        Tab::Dictation => Icon::Microphone,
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
mod tests {
    use eframe::egui::{Pos2, Rect, Shape};

    use super::*;
    use crate::keys::{Bind, Hotkey};
    use crate::slang::{Chosen, SETS};
    use crate::tr::{self, Ui as Lang};

    /// As wide as a section beside the menu.
    const SIZE: egui::Vec2 = vec2(649.0, 3000.0);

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
        check("the menu", texts(&mut w, &ctx, |w, ui| {
            ui.set_max_width(MENU_WIDTH - 48.0);
            w.menu(ui)
        }), &[]);
        check("languages", texts(&mut w, &ctx, Window::languages_tab), &[]);
        for slot in [Slot::Undo, w.s.user_of(w.s.binds[1].key, Slot::Undo).unwrap()] {
            w.note = Some((Slot::Lang(0), Note::Taken(w.s.binds[1].key, slot)));
            check("a taken key", texts(&mut w, &ctx, Window::languages_tab), &[]);
        }
        check("dictation", texts(&mut w, &ctx, Window::dictation_tab), &[]);
        check("words", texts(&mut w, &ctx, Window::words_tab), &[]);
        check("snippets", texts(&mut w, &ctx, Window::snippet_rows), &[]);
        check("apps", texts(&mut w, &ctx, Window::rule_rows), &["telegram", "TelegramDesktop", "Telegram"]);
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
