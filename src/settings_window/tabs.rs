//! The settings: the menu at the side, and beside it the chosen section, which scrolls.

use eframe::egui::{self, Align, FontId, Frame, Key, Layout, Margin, Modifiers, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, vec2};

use super::*;
use crate::look::Windows;
use crate::{platform, sounds};
use crate::tr::{self, fill, tr};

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
/// For how long a row that was found stands out.
const SHOWN_FOR: Duration = Duration::from_millis(2500);

/// A row to be shown in its section.
pub(super) struct Found {
    anchor: &'static str,
    until: Instant,
    scrolled: bool,
}

impl Found {
    fn new(anchor: &'static str) -> Found {
        Found { anchor, until: Instant::now() + SHOWN_FOR, scrolled: false }
    }

    /// The row with this anchor, if there is one.
    pub(super) fn named(anchor: &str) -> Option<Found> {
        search::ITEMS.iter().find(|i| i.anchor == anchor).map(|i| Found::new(i.anchor))
    }
}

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

    /// In place of the section: every setting with these words, where it is, and its switch or choice if it's simple.
    fn results(&mut self, ui: &mut Ui) {
        let found = search::find(&self.query);
        section(ui, &fill("Found: {n}", &[("n", &found.len().to_string())]));
        if found.is_empty() {
            return caption(ui, tr("Nothing by these words. Try another one."));
        }
        let mut open = None;
        card(ui, |ui| {
            for (i, item) in found.iter().filter_map(|e| search::ITEMS.iter().find(|i| i.entry == *e)).enumerate() {
                if i > 0 {
                    line(ui);
                }
                // Each with names of its own for what is in it.
                ui.push_id(item.entry.title, |ui| {
                    if self.result_row(ui, item) {
                        open = Some(item);
                    }
                });
            }
        });
        caption(ui, tr("Simple switches and choices work right here."));
        if let Some(item) = open {
            self.go(Tab::named(item.entry.tab));
            self.found = Some(Found::new(item.anchor));
            ui.ctx().request_repaint();
        }
    }

    /// True if its section is to be opened.
    fn result_row(&mut self, ui: &mut Ui, item: &search::Item) -> bool {
        const HIGH: f32 = 56.0;
        let c = colors(ui);
        let (title, width) = (item.entry.title, ui.available_width());
        let at = Rect::from_min_size(ui.cursor().min, vec2(width, HIGH));
        let mut right = ui.new_child(UiBuilder::new().max_rect(at).layout(Layout::right_to_left(Align::Center)));
        // How long texts are kept is chosen only where it says what that would delete.
        let simple = title != "Keep the texts" && self.control(&mut right, title);
        let mut open = !simple && right.button(tr("Open")).clicked();
        let room = width - right.min_rect().width() - 14.0;

        let tab = Tab::ALL.iter().find(|t| t.2 == item.entry.tab).map_or("", |t| t.1);
        let mut path = tr(tab).to_string();
        if !item.part.is_empty() && tr(item.part) != path {
            path += &format!(" → {}", tr(item.part));
        }
        let name = ui.painter().layout_job(marked(tr(title), &self.query, c.text, accent_text(ui), room));
        let under = ui.painter().layout(path.clone(), FontId::proportional(12.5), c.quiet, room);
        let text = name.size().y + under.size().y;
        let (rect, _) = ui.allocate_exact_size(vec2(width, HIGH.max(text + 16.0)), Sense::hover());
        let top = pos2(rect.left(), rect.center().y - text / 2.0);
        let words = Rect::from_min_size(top, vec2(room, text));
        let r = ui.interact(words, ui.scope_id().with("open"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if r.has_focus() {
            ui.painter().rect_stroke(words.expand(3.0), 5.0, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
        }
        let below = top + vec2(0.0, name.size().y);
        ui.painter().galley(top, name, c.text);
        ui.painter().galley(below, under, c.quiet);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {path}", tr(title))));
        open |= r.clicked();
        open
    }

    /// Makes the found row stand out for a while, and scrolls to it. It's looked for among what is drawn, so that the
    /// sections need know nothing of this.
    fn mark_found(&mut self, ui: &mut Ui) {
        let Some(found) = &mut self.found else { return };
        let now = Instant::now();
        if now >= found.until {
            self.found = None;
            return;
        }
        let (text, area) = (tr(found.anchor), ui.min_rect());
        let middle = ui.ctx().graphics(|g| {
            g.get(ui.layer_id())?.all_entries().find_map(|s| match &s.shape {
                Shape::Text(t) if t.galley.text() == text && t.pos.x >= area.left() => Some(t.pos.y + t.galley.size().y / 2.0),
                _ => None,
            })
        });
        // Not every row is there for everyone.
        let Some(middle) = middle else { return };
        let row = Rect::from_x_y_ranges(area.x_range(), middle - 20.0..=middle + 20.0).expand2(vec2(8.0, 0.0));
        ui.painter().rect(row, 8.0, accent(ui).gamma_multiply(0.16), Stroke::new(1.5, accent_text(ui)), StrokeKind::Inside);
        if !found.scrolled {
            found.scrolled = true;
            ui.scroll_to_rect(row, Some(Align::Center));
        }
        ui.ctx().request_repaint_after(found.until - now);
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

/// A title with what was typed of it in color.
fn marked(title: &str, typed: &str, color: egui::Color32, mark: egui::Color32, width: f32) -> LayoutJob {
    // Letter by letter, so that the places are those of the title itself.
    let small = |s: &str| s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect::<Vec<_>>();
    let (letters, shown) = (small(title), title.chars().collect::<Vec<_>>());
    let mut on = vec![false; shown.len()];
    for word in typed.split_whitespace().map(small) {
        if let Some(at) = letters.windows(word.len()).position(|w| w == word) {
            on[at..at + word.len()].fill(true);
        }
    }
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    for (i, c) in shown.into_iter().enumerate() {
        let format = egui::TextFormat { font_id: if on[i] { FontId::new(14.0, bold()) } else { FontId::proportional(14.0) }, color: if on[i] { mark } else { color }, ..Default::default() };
        job.append(c.encode_utf8(&mut [0; 4]), 0.0, format);
    }
    job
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
        // With an old conversation, which is said to be deleted; and with a language that was removed since.
        let talks = std::env::temp_dir().join(format!("hovirka-tabs-{}", std::process::id()));
        let store = crate::talk::store::Store { folder: talks.clone() };
        store.begin("2000-01-01 10:00").unwrap();
        w.talks = talks.clone();
        for (keep, lang) in [(Keep::Always, None), (Keep::Month, Some("uk")), (Keep::Session, Some("ar-MR"))] {
            (w.s.talk_keep, w.s.talk_lang, w.doomed) = (keep, lang.map(String::from), None);
            check("conversations", texts(&mut w, &ctx, Window::talks_tab), &[]);
            assert_eq!(w.doomed.map(|d| d.2), (keep != Keep::Always).then_some(1));
        }
        _ = std::fs::remove_dir_all(&talks);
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
        for step in [1, 2, 3] {
            for tried in ["", "Так"] {
                (w.step, w.try_text) = (step, tried.into());
                check("setup", texts(&mut w, &ctx, Window::setup), &[]);
            }
        }
    }

    /// Every setting of the search is where it says, under the words that are shown once it's found.
    #[test]
    fn what_is_found_is_in_its_section() {
        let binds = [("uk", 0), ("en", 1)].map(|(lang, n)| Bind { key: Hotkey::first(n).unwrap(), lang: lang.into() });
        let (mut w, ctx) = window(Mode::Panel, Settings { binds: binds.into(), cloud: true, ..long() });
        for item in search::ITEMS {
            // Only for those who have something to delete, or to allow.
            if ["Languages you no longer use", "Permissions"].contains(&item.entry.title) {
                continue;
            }
            w.go(Tab::named(item.entry.tab));
            let found = texts(&mut w, &ctx, |w, ui| w.body(ui));
            assert!(found.iter().any(|t| t.1 == tr::tr(item.anchor)), "{}: {}", item.entry.title, item.anchor);
        }
    }

    #[test]
    fn the_results_fit_in_ukrainian() {
        let (mut w, ctx) = window(Mode::Panel, long());
        for item in search::ITEMS {
            tr::set(Lang::Ukrainian);
            w.query = tr::tr(item.entry.title).to_string();
            let found = texts(&mut w, &ctx, |w, ui| w.results(ui));
            let names: Vec<&str> = w.query.split(|c: char| !c.is_ascii_alphabetic()).collect();
            // A long list of the microphones' own names is cut short.
            check(item.entry.title, found.into_iter().filter(|t| !t.2).collect(), &names);
        }
    }

    #[test]
    fn a_switch_works_among_the_results_and_a_name_opens_its_section() {
        let (mut w, ctx) = window(Mode::Panel, Settings { hands_free: false, ..long() });
        let draw = |w: &mut Window, events: Vec<egui::Event>| {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(649.0, 600.0))), events, focused: true, ..Default::default() };
            _ = ctx.run_ui(input, |ui| w.body(ui));
        };
        let click = |at: Pos2| {
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            vec![egui::Event::PointerMoved(at), button(true), button(false)]
        };
        w.query = "hands".into();
        draw(&mut w, vec![]);
        for y in (20..200).step_by(6) {
            if !w.s.hands_free {
                draw(&mut w, click(pos2(590.0, y as f32)));
            }
        }
        assert!(w.s.hands_free && !w.query.is_empty());
        for y in (20..200).step_by(6) {
            if !w.query.is_empty() {
                draw(&mut w, click(pos2(50.0, y as f32)));
            }
        }
        assert_eq!((w.tab, w.found.as_ref().map(|f| f.anchor)), (Tab::Dictation, Some("Hands-free")));
        draw(&mut w, vec![]);
        assert!(w.found.as_ref().is_some_and(|f| f.scrolled));
        // Also a row that is below what one sees.
        w.go(Tab::Dictation);
        w.found = Some(Found::new("Milestones"));
        draw(&mut w, vec![]);
        assert!(w.found.as_ref().is_some_and(|f| f.scrolled));
    }

    /// A click on a part of one row changes that row's setting, and no other.
    #[test]
    fn each_choice_of_the_look_changes_only_its_own_setting() {
        let all = |s: &Settings| [s.look.size, s.look.lines, s.look.solid as usize, s.look.windows as usize, s.ui.map_or(0, |u| u as usize + 1)];
        let first = || {
            let mut s = Settings { ui: None, ..long() };
            (s.look.size, s.look.lines, s.look.solid, s.look.windows) = (0, 3, false, Windows::Dark);
            window(Mode::Panel, s)
        };
        // The text to click, which of the settings it's for, and what that becomes.
        let clicks = [("M", 0), ("L", 0), ("XL", 0), ("1", 1), ("2", 1), ("Суцільне", 2), ("Світлі", 3), ("English", 4), ("Українська", 4)];
        for (name, setting) in clicks {
            let (mut w, ctx) = first();
            let before = all(&w.s);
            let shown = texts(&mut w, &ctx, Window::look_tab);
            let at = shown.iter().find(|t| t.1 == name).unwrap_or_else(|| panic!("{name}: {:?}", shown.iter().map(|t| &t.1).collect::<Vec<_>>())).0.center();
            let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
            for events in [vec![egui::Event::PointerMoved(at)], vec![button(true)], vec![button(false)], vec![]] {
                let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SIZE)), events, focused: true, ..Default::default() };
                _ = ctx.run_ui(input, |ui| _ = Frame::new().inner_margin(Margin::symmetric(24, 6)).show(ui, |ui| w.look_tab(ui)));
            }
            let after = all(&w.s);
            let changed: Vec<usize> = (0..after.len()).filter(|&i| after[i] != before[i]).collect();
            assert_eq!(changed, [setting], "{name}: {before:?} became {after:?}");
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
