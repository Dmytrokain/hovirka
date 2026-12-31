//! The welcome tour (`--tour`) and "What's new" (`--news`) on Windows and Linux: a stage that plays what a feature does,
//! and under it the switches for it. `demo::Stage` says what happens when; this draws it. macOS has its own, in Swift.

use std::time::Duration;

use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, PointerButton, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, text::TextFormat, vec2};

use crate::cloud::{Service, Target};
use crate::demo::{Demo, Look, Options, Stage, View};
use crate::keys::Hotkey;
use crate::settings::NEWS;
use crate::settings_window::{ACCENT, Mode, Window, accent_button, bold, browse, card, colors, field, keycap, line, open, row, segments, switch, switch_row};
use crate::{langs, words};

const CHANGES_URL: &str = "https://github.com/Dmytrokain/hovirka/releases";

/// What each step of the tour plays, and what the news play.
const STEPS: [&[Demo]; 5] = [
    &[Demo::Hold],
    &[Demo::Free],
    &[Demo::Line, Demo::Um, Demo::Undo],
    &[Demo::Name, Demo::Snippet, Demo::Own],
    &[Demo::Friendlier, Demo::Shorter, Demo::English],
];
const NEWS_PLAYS: &[Demo] = &[Demo::Friendlier, Demo::Free, Demo::Line, Demo::Undo, Demo::Snippet];
const TITLES: [&str; 5] = ["Hold, speak, let go", "Or keep your hands free", "Say the line breaks too", "Teach it your words", "Rewrite with AI"];

/// The stage is dark in both themes, in the colors of the words on screen (`label`).
const NIGHT: Color32 = Color32::from_rgb(10, 22, 48);
const PAPER: Color32 = Color32::from_rgb(250, 250, 252);
const PALE: Color32 = Color32::from_rgb(200, 220, 255);
const BLUE: Color32 = Color32::from_rgb(90, 200, 250);
const CHIP: Color32 = Color32::from_rgb(23, 38, 74);
const EDGE: Color32 = Color32::from_rgb(42, 59, 99);
const INK: Color32 = Color32::from_rgb(26, 26, 26);
/// How often the stage is drawn while something moves.
const FRAME: Duration = Duration::from_millis(33);

/// What the tour or the news have beside the settings.
pub(crate) struct Show {
    stage: Stage,
    step: usize,
    /// The user wants no animations.
    still: bool,
    /// The user's own snippet, as they type it, and what "Add" added last, so that it isn't added twice.
    phrase: String,
    full: String,
    added: String,
    /// Whether the user has changed these switches here. Until then the stage plays with them on, to show what they do.
    commands_chosen: bool,
    fillers_chosen: bool,
    /// The stage's key is held by the keyboard, or by the mouse.
    by_key: bool,
    by_mouse: bool,
    /// The settings the stage was last drawn with, to play again what a change of them shows.
    was: Option<(bool, bool, bool, String, Service)>,
}

/// Whether the system says to leave animations out.
fn still() -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on = 1i32;
        let asked = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        asked != 0 && on == 0
    }
    // GNOME's setting; elsewhere there is no answer, and it moves.
    #[cfg(not(windows))]
    {
        let out = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "enable-animations"]).output();
        out.is_ok_and(|o| o.stdout.starts_with(b"false"))
    }
}

impl Show {
    pub(crate) fn new(mode: Mode) -> Show {
        let still = still();
        let demos = if mode == Mode::News { NEWS_PLAYS } else { STEPS[0] };
        Show {
            stage: Stage::new(demos, still, Duration::ZERO),
            step: 0,
            still,
            phrase: String::new(),
            full: String::new(),
            added: String::new(),
            commands_chosen: false,
            fillers_chosen: false,
            by_key: false,
            by_mouse: false,
            was: None,
        }
    }

    pub(crate) fn draw(&mut self, w: &mut Window, ui: &mut Ui) {
        let news = w.mode == Mode::News;
        ui.spacing_mut().item_spacing.y = 0.0;
        self.follow(w, ui);
        // The stage stays in sight while the rest scrolls on a low screen.
        self.board(w, ui);
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(24, 0)).show(ui, |ui| {
                ui.add_space(22.0);
                if news { self.news(w, ui) } else { self.tour(w, ui) }
                ui.add_space(18.0);
            });
        });
    }

    fn now(ui: &Ui) -> Duration {
        Duration::from_secs_f64(ui.input(|i| i.time).max(0.0))
    }

    /// Plays what was switched or chosen, here or in the settings.
    fn follow(&mut self, w: &Window, ui: &Ui) {
        let s = &w.s;
        let is = (s.hands_free, s.commands, s.fillers, s.name.clone(), s.service);
        let Some(was) = self.was.replace(is.clone()) else { return };
        let now = Self::now(ui);
        let news = w.mode == Mode::News;
        let playing = self.stage.view(&self.options(w), now).demo;
        if news && was.0 != is.0 {
            self.stage.play(Demo::Free, now);
        }
        if (news || self.step == 2) && was.1 != is.1 {
            self.stage.play(if playing == Demo::Undo { Demo::Undo } else { Demo::Line }, now);
        }
        if self.step == 2 && !news && was.2 != is.2 {
            self.stage.play(Demo::Um, now);
        }
        if self.step == 4 && (was.3 != is.3 || was.4 != is.4) {
            self.stage.play(playing, now);
        }
    }

    fn options(&self, w: &Window) -> Options {
        let s = &w.s;
        Options {
            commands: s.commands || !self.commands_chosen,
            fillers: s.fillers || !self.fillers_chosen,
            name: s.name.clone(),
            service: s.service,
            say: self.phrase.clone(),
            types: self.full.clone(),
        }
    }

    fn go(&mut self, w: &mut Window, step: usize, now: Duration) {
        w.rename(); // a name may still be in its box
        self.step = step;
        self.stage = Stage::new(STEPS[step], self.still, now);
        (self.by_key, self.by_mouse) = (false, false);
    }

    // ---- The stage ----

    /// Presses and releases the key on the stage, by the keyboard: Space and Enter, and the dictation key itself.
    fn keys(&mut self, w: &Window, ui: &Ui, on_key: egui::Id, now: Duration) {
        if !ui.input(|i| i.focused) {
            // The release goes elsewhere with the focus.
            self.stage.release(now);
            (self.by_key, self.by_mouse) = (false, false);
            return;
        }
        let real = w.s.binds.first().and_then(|b| egui_key(&b.key.name()));
        // Elsewhere, Space and Enter belong to what has the focus.
        let free = ui.memory(|m| m.focused()).is_none_or(|f| f == on_key);
        for e in ui.input(|i| i.events.clone()) {
            let egui::Event::Key { key, physical_key, pressed, repeat, modifiers } = e else { continue };
            let dictation = real.is_some_and(|k| key == k || physical_key == Some(k));
            let other = free && matches!(key, egui::Key::Space | egui::Key::Enter) && !(modifiers.ctrl || modifiers.alt || modifiers.command);
            if !(dictation || other) {
                continue;
            }
            if !pressed {
                self.by_key = false;
                if !self.by_mouse {
                    self.stage.release(now);
                }
            } else if !repeat {
                self.by_key = true;
                self.stage.press(now);
            }
        }
    }

    fn board(&mut self, w: &mut Window, ui: &mut Ui) {
        let news = w.mode == Mode::News;
        let height = if news { 290.0 } else { 300.0 };
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let now = Self::now(ui);
        let key_name = &w.s.binds.first().map(|b| b.key).or(Hotkey::first(0)).map_or(String::new(), |k| k.name());
        let under = Rect::from_min_max(pos2(all.left(), all.bottom() - 64.0), pos2(all.right(), all.bottom() - 20.0));
        let keyed = !news && self.step < 2;

        // What the user does, before asking what to show.
        let mut key = None;
        let mut chips = Vec::new();
        if keyed {
            let name = ui.painter().layout_no_wrap(key_name.clone(), FontId::new(15.0, bold()), PAPER);
            let width = (name.size().x + 32.0).max(120.0);
            // The key, then the hint in 190 points.
            let left = all.center().x - (width + 8.0 + 198.0) / 2.0;
            let rect = Rect::from_min_size(pos2(left, under.top()), vec2(width, 44.0));
            let id = egui::Id::unique("stage key");
            let r = ui.interact(rect, id, Sense::click_and_drag());
            self.keys(w, ui, id, now);
            let down = r.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
            if down && !self.by_mouse {
                self.stage.press(now);
            } else if !down && r.clicked_by(PointerButton::Primary) && !self.by_mouse {
                // Down and up between two frames.
                self.stage.press(now);
                self.stage.release(now);
            } else if !down && self.by_mouse && !self.by_key {
                self.stage.release(now);
            }
            self.by_mouse = down;
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, key_name));
            key = Some((rect, name, r.has_focus()));
        } else {
            let labels: &[(Demo, &str)] = match self.step {
                _ if news => &[(Demo::Friendlier, "Rewrite"), (Demo::Free, "Hands-free"), (Demo::Line, "New line"), (Demo::Undo, "Undo"), (Demo::Snippet, "Snippet")],
                2 => &[(Demo::Line, "New line"), (Demo::Um, "Um"), (Demo::Undo, "Undo that")],
                3 => &[(Demo::Name, "A name"), (Demo::Snippet, "A snippet"), (Demo::Own, "Yours")],
                _ => &[(Demo::Friendlier, "Friendlier"), (Demo::Shorter, "Shorter"), (Demo::English, "In English")],
            };
            let texts: Vec<_> = labels.iter().map(|l| (l.0, l.1, ui.painter().layout_no_wrap(l.1.into(), FontId::new(13.0, bold()), Color32::PLACEHOLDER))).collect();
            let width: f32 = texts.iter().map(|t| t.2.size().x + 30.0).sum::<f32>() + 8.0 * (texts.len() - 1) as f32;
            let mut left = all.center().x - width / 2.0;
            for (demo, label, text) in texts {
                let rect = Rect::from_min_size(pos2(left, under.top() + 6.0), vec2(text.size().x + 30.0, 32.0));
                left = rect.right() + 8.0;
                let r = ui.interact(rect, egui::Id::unique(("chip", label)), Sense::click());
                if r.clicked() {
                    self.stage.play(demo, now);
                }
                chips.push((demo, label, rect, text, r));
            }
        }

        let v = self.stage.view(&self.options(w), now);
        if v.moving {
            ui.ctx().request_repaint_after(FRAME);
        }
        let p = ui.painter().with_clip_rect(all.intersect(ui.clip_rect()));
        p.rect_filled(all, 0.0, NIGHT);
        let box_bottom = paper(&p, all, &v.typed);
        words_and_wave(&p, all, &v, key_name, (box_bottom + under.top()) / 2.0, now);

        if let Some((rect, name, focused)) = key {
            // A key with some depth, which goes down.
            let top = rect.translate(vec2(0.0, if v.lit { 2.0 } else { 0.0 }));
            if !v.lit {
                p.rect_filled(rect.translate(vec2(0.0, 2.0)), 9.0, EDGE);
            }
            p.rect(top, 9.0, if v.lit { BLUE } else { CHIP }, Stroke::new(1.0, if v.lit { BLUE } else { EDGE }), StrokeKind::Inside);
            p.galley_with_override_text_color(top.center() - name.size() / 2.0, name, if v.lit { NIGHT } else { PAPER });
            if focused {
                p.rect_stroke(rect.expand(3.0), 12.0, Stroke::new(2.0, BLUE), StrokeKind::Outside);
            }
            let mut job = LayoutJob::simple(v.hint.into(), FontId::proportional(13.0), PALE, 182.0);
            job.wrap.max_rows = 2;
            let hint = p.layout_job(job);
            p.galley(pos2(rect.right() + 16.0, rect.center().y - hint.size().y / 2.0), hint, PALE);
        }
        for (demo, label, rect, text, r) in chips {
            let on = v.demo == demo;
            let fill = if on { BLUE } else if r.hovered() { EDGE } else { CHIP };
            p.rect(rect, 16.0, fill, Stroke::new(1.0, if on { BLUE } else { EDGE }), StrokeKind::Inside);
            p.galley_with_override_text_color(rect.center() - text.size() / 2.0, text, if on { NIGHT } else { PAPER });
            if r.has_focus() {
                p.rect_stroke(rect.expand(3.0), 19.0, Stroke::new(2.0, BLUE), StrokeKind::Outside);
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, label));
        }
    }

    // ---- The tour ----

    fn tour(&mut self, w: &mut Window, ui: &mut Ui) {
        let step = self.step;
        let c = colors(ui);
        let key = w.s.binds.first().map(|b| b.key).or(Hotkey::first(0)).map_or(String::new(), |k| k.name());
        let subtitle = match step {
            0 => format!("Hold {key} in any app and talk. Your words are typed at the cursor when you let go."),
            1 => "Tap the key twice and talk without holding it. One more press finishes.".into(),
            2 => "“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out.".into(),
            3 => "Names it should know, and short phrases that stand for longer texts. Add one of yours.".into(),
            _ => "End with a request, and call it any name you like: Hovirka, Jarvis, Max.".into(),
        };
        centered(ui, TITLES[step], FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        // The last one is short enough for one line, which leaves its taller card room.
        centered(ui, &subtitle, FontId::proportional(14.0), c.quiet, if step == 4 { 460.0 } else { 390.0 });
        ui.add_space(14.0);
        match step {
            0 => self.key_card(w, ui),
            1 => card(ui, |ui| _ = switch_row(ui, &mut w.s.hands_free, "Hands-free")),
            2 => card(ui, |ui| {
                self.commands_chosen |= switch_row(ui, &mut w.s.commands, "Spoken commands");
                line(ui);
                self.fillers_chosen |= switch_row(ui, &mut w.s.fillers, "Leave out “um”");
            }),
            3 => self.snippet_card(w, ui),
            _ => self.rewrite_card(w, ui),
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }

        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        let (footer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        // The dots, the current one longer.
        let mut x = footer.center().x - (4.0 * 7.0 + 16.0 + 4.0 * 7.0) / 2.0;
        for i in 0..5 {
            let width = if i == step { 16.0 } else { 7.0 };
            let dot = Rect::from_min_size(pos2(x, footer.center().y - 3.5), vec2(width, 7.0));
            ui.painter().rect_filled(dot, 3.5, if i == step { ACCENT } else { c.quiet.gamma_multiply(0.45) });
            x += width + 7.0;
        }
        let mut left = ui.new_child(UiBuilder::new().max_rect(footer).layout(Layout::left_to_right(Align::Center)));
        if step < 4 && link(&mut left, "Skip").clicked() {
            left.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let now = Self::now(ui);
        let mut right = ui.new_child(UiBuilder::new().max_rect(footer).layout(Layout::right_to_left(Align::Center)));
        if accent_button(&mut right, if step < 4 { "Next" } else { "Done" }, true).clicked() {
            if step < 4 {
                self.go(w, step + 1, now);
                right.ctx().request_repaint();
            } else {
                right.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if step > 0 && right.add(egui::Button::new("Back").min_size(vec2(0.0, 32.0))).clicked() {
            self.go(w, step - 1, now);
            right.ctx().request_repaint();
        }
    }

    /// The user's first language, with its key and whether it's ready.
    fn key_card(&mut self, w: &mut Window, ui: &mut Ui) {
        let (Some(b), Some(model)) = (w.s.binds.first().cloned(), w.wanted().first().copied()) else { return };
        card(ui, |ui| {
            row(ui, |ui| {
                keycap(ui, &b.key.name());
                ui.label(langs::name(&b.lang).unwrap_or("?"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(m) = model {
                        w.status(ui, m, false);
                    }
                });
            });
        });
    }

    fn snippet_card(&mut self, w: &mut Window, ui: &mut Ui) {
        card(ui, |ui| {
            ui.add_space(5.0);
            row(ui, |ui| {
                let typed = (self.phrase.clone(), self.full.clone());
                ui.add(field(&mut self.phrase, "my address", 130.0).id(egui::Id::unique("phrase")));
                ui.label("→");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let new = format!("{}\n{}", self.phrase, self.full);
                    let can = snippet(&self.phrase, &self.full).is_some() && self.added != new;
                    if ui.add_enabled(can, egui::Button::new("Add").min_size(vec2(0.0, 32.0))).clicked() {
                        self.add(w, Self::now(ui));
                    }
                    let width = ui.available_width();
                    ui.add(field(&mut self.full, "12 Garden Street, Kyiv", width).id(egui::Id::unique("full")));
                });
                if typed != (self.phrase.clone(), self.full.clone()) {
                    self.stage.play(Demo::Own, Self::now(ui));
                    ui.ctx().request_repaint();
                }
            });
            ui.add_space(5.0);
        });
    }

    fn add(&mut self, w: &mut Window, now: Duration) {
        let Some(entry) = snippet(&self.phrase, &self.full) else { return };
        w.s.snippets.extend(words::lines(&entry));
        self.added = format!("{}\n{}", self.phrase, self.full);
        self.stage.play(Demo::Own, now);
    }

    fn rewrite_card(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            row(ui, |ui| {
                if let Some(i) = segments(ui, &["Claude", "GPT", "Other server"], w.s.service as usize) {
                    w.s.service = Service::ALL[i];
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Set it up…").clicked() {
                        w.problem = open("--settings").err();
                    }
                });
            });
            row(ui, |ui| {
                ui.label("Call it");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(field(&mut w.name, "Hovirka", 150.0).id(egui::Id::unique("name"))).lost_focus() {
                        w.rename();
                    }
                });
            });
            let note = match w.s.service {
                Service::Claude => "Needs your own API key. Only the text of that dictation goes to Anthropic, never your voice.",
                Service::Gpt => "Needs your own API key. Only the text of that dictation goes to OpenAI, never your voice.",
                Service::Server if Target::of(&w.s).stays_here() => "The text of that dictation stays on this computer, and your voice too.",
                Service::Server => "Only the text of that dictation goes to your server, never your voice.",
            };
            ui.add(egui::Label::new(RichText::new(note).size(12.0).color(c.quiet)).wrap());
            ui.add_space(6.0);
        });
    }

    // ---- What's new ----

    fn news(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        centered(ui, &format!("New in Hovirka {NEWS}"), FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        centered(ui, "End a dictation with a request, and it’s rewritten or translated. Everything here is off until you want it.", FontId::proportional(14.0), c.quiet, 340.0);
        ui.add_space(20.0);
        let mut settings = false;
        card(ui, |ui| {
            let mut set_up = |ui: &mut Ui, button: &str| settings |= ui.button(button).clicked();
            item(ui, "Rewrite with AI", "With Claude, GPT or a server of your own.", |ui| set_up(ui, "Set it up…"));
            line(ui);
            item(ui, "Hands-free", "Tap the key twice, then speak without holding it.", |ui| _ = switch(ui, &mut w.s.hands_free, "Hands-free"));
            line(ui);
            item(ui, "Spoken commands", "Say “new line”, “new paragraph” or “undo that”.", |ui| {
                self.commands_chosen |= switch(ui, &mut w.s.commands, "Spoken commands");
            });
            line(ui);
            item(ui, "Undo key", "One press takes back what was just dictated.", |ui| set_up(ui, "Choose a key…"));
            line(ui);
            item(ui, "Snippets and app rules", "A phrase for a longer text; a style for each app.", |ui| set_up(ui, "Add some…"));
        });
        if settings {
            w.problem = open("--settings").err();
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }
        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.spacing_mut().item_spacing.x = 18.0;
            if link(ui, "All changes").clicked() {
                w.problem = browse(CHANGES_URL).err();
            }
            if link(ui, "Take the tour").clicked() {
                match open("--tour") {
                    Ok(()) => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                    Err(e) => w.problem = Some(e),
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if accent_button(ui, "Got it", true).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

/// The dictation key as egui knows it, if it does.
fn egui_key(name: &str) -> Option<egui::Key> {
    Some(match name {
        "Right Ctrl" => egui::Key::ControlRight,
        "Right Alt" => egui::Key::AltRight,
        "Scroll Lock" => egui::Key::ScrollLock,
        _ => return egui::Key::from_name(name),
    })
}

/// The settings' entry for a phrase and its text, if it can be one.
fn snippet(phrase: &str, text: &str) -> Option<String> {
    let (phrase, text) = (phrase.trim(), text.trim().replace("\r\n", "\n").replace(['\r', '\n'], r"\n"));
    (!phrase.is_empty() && !phrase.contains(['=', '\r', '\n']) && !text.is_empty()).then(|| format!("{phrase} = {text}"))
}

/// The program's text box with its cursor. Returns its bottom.
fn paper(p: &egui::Painter, all: Rect, typed: &str) -> f32 {
    let mut job = LayoutJob::simple(typed.into(), FontId::proportional(15.0), INK, 332.0);
    job.wrap.max_rows = 4;
    job.sections.iter_mut().for_each(|s| s.format.line_height = Some(22.0));
    let text = p.layout_job(job);
    let rect = Rect::from_min_size(pos2(all.center().x - 180.0, all.top() + 22.0), vec2(360.0, (text.size().y + 24.0).max(68.0)));
    p.rect_filled(rect, 9.0, PAPER);
    let at = rect.min + vec2(14.0, 12.0);
    let end = text.pos_from_cursor(egui::text::CCursor::new(typed.chars().count()));
    p.galley(at, text, INK);
    let caret = Rect::from_min_size(at + vec2(end.left() + 1.0, end.top() + 2.0), vec2(2.0, 18.0));
    p.rect_filled(caret, 0.0, ACCENT);
    rect.bottom()
}

/// The words as they would be on screen, and the wave with the language and the key, around `middle`.
fn words_and_wave(p: &egui::Painter, all: Rect, v: &View, key: &str, middle: f32, now: Duration) {
    let font = FontId::new(19.0, bold());
    let mut job = LayoutJob { halign: Align::Center, ..Default::default() };
    job.wrap.max_width = all.width() - 44.0;
    job.wrap.max_rows = 3;
    for (i, word) in v.words.iter().enumerate() {
        let color = match word.look {
            Look::Plain => PAPER,
            Look::Command => BLUE,
            Look::Unsure => PALE.gamma_multiply(0.6),
            Look::Skipped => PALE,
        };
        let format = TextFormat { font_id: font.clone(), color, line_height: Some(26.0), ..Default::default() };
        if i > 0 {
            job.append(" ", 0.0, format.clone());
        }
        let strikethrough = if word.look == Look::Skipped { Stroke::new(1.5, PALE) } else { Stroke::NONE };
        job.append(&word.text, 0.0, TextFormat { strikethrough, ..format });
    }
    let words = p.layout_job(job);
    let high = words.size().y.max(26.0);
    let top = middle - (high + 6.0 + 24.0) / 2.0;
    p.galley(pos2(all.center().x, top), words, PAPER);

    let small = |text: &str, color| p.layout_no_wrap(text.into(), FontId::proportional(13.0), color);
    let (lang, key) = (small(v.lang, PALE), small(key, if v.loud >= 0.2 { BLUE } else { PALE }));
    let y = top + high + 6.0 + 12.0;
    let left = all.center().x - (lang.size().x + 12.0 + 200.0 + 12.0 + key.size().x) / 2.0;
    let from = left + lang.size().x + 12.0;
    p.galley(pos2(left, y - lang.size().y / 2.0), lang, PALE);
    p.galley(pos2(from + 212.0, y - key.size().y / 2.0), key, PALE);
    wave(p, pos2(from, y), v.loud, now);
}

/// 200 points wide, fading at its ends.
fn wave(p: &egui::Painter, from: Pos2, loud: f32, now: Duration) {
    let t = now.as_secs_f32() * 1000.0;
    let points = (0..=60)
        .map(|k| {
            let x = k as f32 / 60.0;
            let envelope = (std::f32::consts::PI * x).sin().max(0.0).powf(1.6);
            let swing = 0.75 * (x * 21.0 - t / 90.0).sin() + 0.25 * (x * 9.0 + t / 140.0).sin();
            pos2(from.x + x * 200.0, from.y - envelope * loud * 10.0 * swing)
        })
        .collect();
    let stroke = egui::epaint::PathStroke::new_uv(2.0, |r, at| {
        let x = (at.x - r.left()) / r.width();
        BLUE.gamma_multiply((x.min(1.0 - x) / 0.2).clamp(0.0, 1.0))
    });
    p.add(egui::Shape::line(points, stroke));
}

/// A paragraph in the middle, no wider than `width`.
fn centered(ui: &mut Ui, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = LayoutJob::simple(text.into(), font, color, width.min(ui.available_width()));
    job.halign = Align::Center;
    let galley = ui.painter().layout_job(job);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(pos2(r.center().x, r.top()), galley, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

fn link(ui: &mut Ui, text: &str) -> egui::Response {
    let color = if ui.visuals().dark_mode { Color32::from_rgb(0x99, 0xEB, 0xFF) } else { ACCENT };
    ui.add(egui::Button::new(RichText::new(text).color(color)).frame(false))
}

/// A feature's row in the news: its name, what it does, and what switches or sets it up.
fn item(ui: &mut Ui, title: &str, note: &str, control: impl FnOnce(&mut Ui)) {
    let c = colors(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 61.0), Sense::hover());
    let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
    control(&mut right);
    let room = rect.with_max_x(right.min_rect().left() - 10.0);
    let mut left = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(Align::Min)));
    left.spacing_mut().item_spacing.y = 2.0;
    left.add_space(11.0);
    left.label(RichText::new(title).family(bold()));
    left.add(egui::Label::new(RichText::new(note).size(12.5).color(c.quiet)).truncate());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keys::Bind;
    use crate::settings::{self, Settings};
    use crate::settings_window::style;

    struct Drawn {
        w: Window,
        show: Show,
        ctx: egui::Context,
        time: f64,
    }

    /// A window on these settings, drawn without a screen. Nothing is saved: only the app's own loop does that.
    fn window(mode: Mode, s: Settings) -> Drawn {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(mode);
        w.take(s);
        let mut show = w.show.take().unwrap();
        show.still = false;
        show.stage = Stage::new(if mode == Mode::News { NEWS_PLAYS } else { STEPS[0] }, false, Duration::ZERO);
        Drawn { w, show, ctx, time: 0.0 }
    }

    impl Drawn {
        /// One frame, `later` seconds after the last. Returns how far right anything reached.
        fn draw(&mut self, later: f64, events: Vec<egui::Event>) -> f32 {
            self.time += later;
            let size = if self.w.mode == Mode::News { vec2(560.0, 795.0) } else { vec2(600.0, 590.0) };
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(self.time), events, focused: true, ..Default::default() };
            let mut right = 0.0;
            _ = self.ctx.run_ui(input, |ui| {
                self.show.draw(&mut self.w, ui);
                right = ui.min_rect().right();
            });
            right
        }

        fn view(&mut self) -> View {
            self.show.stage.view(&self.show.options(&self.w), Duration::from_secs_f64(self.time))
        }
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
    }

    /// The language with the longest name, a long name for the app, and the key with the longest name.
    fn long() -> Settings {
        let lang = langs::all().into_iter().max_by_key(|l| l.1.len()).unwrap().0;
        let key = Hotkey { with: 15, code: Hotkey::named("Numpad 0").unwrap().code };
        Settings { binds: vec![Bind { key, lang: lang.into() }], name: "Найдовше-імʼя-яке-можна-придумати".repeat(4), ..settings::get() }
    }

    #[test]
    fn every_step_and_the_news_fit_their_window() {
        for service in Service::ALL {
            let mut d = window(Mode::Tour, Settings { service, ..long() });
            for (step, demos) in STEPS.iter().enumerate() {
                d.show.go(&mut d.w, step, Duration::from_secs_f64(d.time));
                for &demo in *demos {
                    d.show.stage.play(demo, Duration::from_secs_f64(d.time));
                    (d.show.phrase, d.show.full) = ("довга фраза ".repeat(20), "є\n".repeat(200));
                    for later in [0.0, 1.0, 5.0, 30.0] {
                        assert!(d.draw(later, vec![]) <= 600.0, "step {step}, {demo:?}");
                    }
                }
            }
        }
        let mut d = window(Mode::News, long());
        for &demo in NEWS_PLAYS {
            d.show.stage.play(demo, Duration::from_secs_f64(d.time));
            assert!(d.draw(1.0, vec![]) <= 560.0 && d.draw(10.0, vec![]) <= 560.0, "{demo:?}");
        }
    }

    #[test]
    fn the_key_is_held_by_space_and_by_itself() {
        let s = Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: "en".into() }], ..settings::get() };
        let mut d = window(Mode::Tour, s);
        d.draw(0.0, vec![]);
        for held in [egui::Key::Space, egui::Key::ControlRight] {
            d.draw(0.1, vec![key(held, true)]);
            d.draw(0.5, vec![]);
            assert_eq!(d.view().hint, "Let go to type it", "{held:?}");
            d.draw(0.1, vec![key(held, false)]);
            assert_eq!(d.view().hint, "Press and hold it to try");
        }
        // Focus lost while it's held.
        d.draw(0.1, vec![key(egui::Key::Enter, true)]);
        d.draw(0.1, vec![egui::Event::WindowFocused(false)]);
        let input = egui::RawInput { focused: false, time: Some(d.time + 0.1), ..Default::default() };
        _ = d.ctx.run_ui(input, |ui| d.show.draw(&mut d.w, ui));
        assert!(!d.view().lit);
    }

    #[test]
    fn the_key_is_held_by_the_mouse_until_let_go_anywhere() {
        let mut d = window(Mode::Tour, long());
        d.draw(0.0, vec![]);
        d.draw(0.1, vec![]);
        let at = d.ctx.read_response(egui::Id::unique("stage key")).unwrap().rect.center();
        let button = |pos, pressed| egui::Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
        d.draw(0.1, vec![egui::Event::PointerMoved(at), button(at, true)]);
        d.draw(0.5, vec![]);
        assert!(d.view().lit);
        d.draw(0.1, vec![egui::Event::PointerMoved(Pos2::ZERO), button(Pos2::ZERO, false)]);
        d.draw(0.1, vec![]);
        assert!(!d.view().lit);
    }

    #[test]
    fn a_switch_shows_on_until_the_user_touches_it() {
        let mut d = window(Mode::Tour, Settings { commands: false, fillers: false, ..settings::get() });
        d.show.go(&mut d.w, 2, Duration::ZERO);
        d.draw(0.0, vec![]);
        let o = d.show.options(&d.w);
        assert!(o.commands && o.fillers);
        d.show.commands_chosen = true;
        assert!(!d.show.options(&d.w).commands);
        // Switched elsewhere: its example is played.
        d.w.s.fillers = true;
        d.draw(1.0, vec![]);
        assert_eq!(d.view().demo, Demo::Um);
    }

    #[test]
    fn a_switch_in_the_news_plays_its_example() {
        let mut d = window(Mode::News, Settings { hands_free: false, ..settings::get() });
        d.draw(0.0, vec![]);
        d.w.s.hands_free = true;
        d.draw(1.0, vec![]);
        assert_eq!(d.view().demo, Demo::Free);
    }

    #[test]
    fn add_makes_a_snippet() {
        let mut d = window(Mode::Tour, Settings { snippets: Vec::new(), ..settings::get() });
        (d.show.phrase, d.show.full) = (" my address ".into(), "Kyiv,\nUkraine".into());
        d.show.add(&mut d.w, Duration::ZERO);
        assert_eq!(d.w.s.snippets, [r"my address = Kyiv,\nUkraine"]);
        assert_eq!(snippet("a = b", "c"), None);
        assert_eq!(snippet("a", "  "), None);
    }
}
