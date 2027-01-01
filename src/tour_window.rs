//! The welcome tour (`--tour`) and "What's new" (`--news`) on Windows and Linux: a stage that plays what a feature does,
//! and under it the switches for it. `demo::Stage` says what happens when; this draws it. macOS has its own, in Swift.
//! What is under the stage of the news, and what it plays, is in `settings_window::news`.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use eframe::egui::{self, Align, Color32, FontId, Frame, Layout, Margin, PointerButton, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, text::LayoutJob, text::TextFormat, vec2};

use crate::cloud::{Service, Target};
use crate::demo::{Demo, Look, Options, Stage, View, talk::Play};
use crate::keys::Hotkey;
use crate::settings::{Settings, Slot};
use crate::settings_window::{Mode, Window, accent, accent_button, bold, card, colors, field, line, link, open_tab, row, segments, switch, switch_row};
use crate::slang::{SETS, Set};
use crate::text::snippets;
use crate::tr::{self, fill, tr};
use crate::{langs, words};

pub(crate) const CHANGES_URL: &str = "https://github.com/Dmytrokain/hovirka/releases";

/// The steps of the tour, in order.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Speak,
    Commands,
    Words,
    Slang,
    Rewrite,
    /// Everything it can do: no stage, only the tiles.
    All,
}

const STEPS: [Step; 6] = [Step::Speak, Step::Commands, Step::Words, Step::Slang, Step::Rewrite, Step::All];

/// Every set's sentence, in the order of `SETS`, where those of one language are together.
static SLANG: [Demo; SETS.len()] = {
    let mut all = [Demo::Slang(0); SETS.len()];
    let mut i = 0;
    while i < all.len() {
        all[i] = Demo::Slang(i);
        i += 1;
    }
    all
};

/// The languages of the user's that have sets of slang.
fn slang_langs(s: &Settings) -> Vec<&'static str> {
    let mut found: Vec<&'static str> = Vec::new();
    for b in &s.binds {
        if let Some(set) = SETS.iter().find(|set| set.lang == b.lang && !found.contains(&set.lang)) {
            found.push(set.lang);
        }
    }
    found
}

/// The language whose slang is shown: the one chosen here, else that of the windows, else the user's first.
fn slang_lang(s: &Settings, chosen: Option<&str>) -> Option<&'static str> {
    let all = slang_langs(s);
    let find = |code: &str| all.iter().copied().find(|l| *l == code);
    chosen.and_then(find).or_else(|| find(tr::now().code())).or_else(|| all.first().copied())
}

/// The sentences of one language's sets.
fn sets_of(lang: Option<&str>) -> &'static [Demo] {
    let from = SETS.iter().position(|set| Some(set.lang) == lang).unwrap_or(0);
    let many = SETS.iter().filter(|set| Some(set.lang) == lang).count();
    &SLANG[from..from + many]
}

/// The stage is dark in both themes, in the colors of the words on screen (`label`).
pub(crate) const NIGHT: Color32 = Color32::from_rgb(10, 22, 48);
pub(crate) const PAPER: Color32 = Color32::from_rgb(250, 250, 252);
pub(crate) const PALE: Color32 = Color32::from_rgb(200, 220, 255);
pub(crate) const BLUE: Color32 = Color32::from_rgb(90, 200, 250);
pub(crate) const CHIP: Color32 = Color32::from_rgb(23, 38, 74);
pub(crate) const EDGE: Color32 = Color32::from_rgb(42, 59, 99);
const INK: Color32 = Color32::from_rgb(26, 26, 26);
const SLANG_INK: Color32 = Color32::from_rgb(0, 88, 168);
/// How often the stage is drawn while something moves.
pub(crate) const FRAME: Duration = Duration::from_millis(33);

/// What the tour or the news have beside the settings.
pub(crate) struct Show {
    stage: Stage,
    /// The stage of the news. They have no other.
    pub(crate) play: Play,
    step: Step,
    /// The language of the slang, if chosen here, and what the stage played when last drawn.
    slang: Option<&'static str>,
    playing: Demo,
    /// The user wants no animations.
    still: bool,
    /// The user's own snippet, as they type it, and what "Add" added last, so that it isn't added twice.
    phrase: String,
    full: String,
    added: String,
    /// Whether the user has changed these switches here. Until then the stage plays with them on, to show what they do.
    pub(crate) commands_chosen: bool,
    fillers_chosen: bool,
    /// The stage's key is held by the keyboard, or by the mouse.
    by_key: bool,
    by_mouse: bool,
    /// The settings the stage was last drawn with, to play again what a change of them shows.
    was: Option<(bool, bool, bool, String, Service)>,
}

/// Whether the system says to leave animations out. Asked once, as on Linux it takes a while.
pub(crate) fn still() -> bool {
    static STILL: OnceLock<bool> = OnceLock::new();
    *STILL.get_or_init(ask_still)
}

fn ask_still() -> bool {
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
    pub(crate) fn new() -> Show {
        let still = still();
        Show {
            stage: Stage::new(&[Demo::Hold, Demo::Free], still, Duration::ZERO),
            play: Play::new(still, Duration::ZERO),
            step: Step::Speak,
            slang: None,
            playing: Demo::Hold,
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

    /// The tour from its last step on: the list of everything.
    pub(crate) fn show_list(&mut self) {
        self.step = Step::All;
        self.stage = Stage::new(&[], self.still, Duration::ZERO);
    }

    /// The steps for this user: without sets for their languages there is nothing to say about slang.
    fn steps(w: &Window) -> Vec<Step> {
        let slang = !slang_langs(&w.s).is_empty();
        STEPS.into_iter().filter(|s| slang || *s != Step::Slang).collect()
    }

    pub(crate) fn draw(&mut self, w: &mut Window, ui: &mut Ui) {
        let news = w.mode == Mode::News;
        ui.spacing_mut().item_spacing.y = 0.0;
        // The languages may be changed elsewhere while this step is shown.
        if !news && !Self::steps(w).contains(&self.step) {
            self.go(w, Step::Rewrite, Self::now(ui));
        }
        self.follow(w, ui);
        // The stage stays in sight while the rest scrolls on a low screen.
        if news {
            self.news_board(ui);
        } else if self.step != Step::All {
            self.board(w, ui);
        }
        ScrollArea::vertical().id_salt(("step", self.step as u8)).auto_shrink(false).show(ui, |ui| {
            Frame::new().inner_margin(Margin::symmetric(24, 0)).show(ui, |ui| {
                ui.add_space(22.0);
                if news { self.news(w, ui) } else { self.tour(w, ui) }
                ui.add_space(18.0);
            });
        });
    }

    /// What the stage of a step plays.
    fn plays(&self, w: &Window, step: Step) -> &'static [Demo] {
        match step {
            Step::Speak => &[Demo::Hold, Demo::Free],
            Step::Commands => &[Demo::Line, Demo::Um, Demo::Undo],
            Step::Words => &[Demo::Name, Demo::Snippet, Demo::Own],
            Step::Slang => sets_of(slang_lang(&w.s, self.slang)),
            Step::Rewrite => &[Demo::Friendlier, Demo::Shorter, Demo::English],
            Step::All => &[],
        }
    }

    pub(crate) fn now(ui: &Ui) -> Duration {
        Duration::from_secs_f64(ui.input(|i| i.time).max(0.0))
    }

    /// Plays what was switched or chosen, here or in the settings.
    fn follow(&mut self, w: &Window, ui: &Ui) {
        let s = &w.s;
        let is = (s.hands_free, s.commands, s.fillers, s.name.clone(), s.service);
        let now = Self::now(ui);
        let Some(was) = self.was.replace(is.clone()) else {
            // They start once the window is there.
            if w.mode == Mode::News {
                self.play = Play::new(self.still, now);
            }
            return;
        };
        // The news show nothing that is switched beside them.
        if w.mode == Mode::News {
            return;
        }
        let playing = self.stage.view(&self.options(w), now).demo;
        if self.step == Step::Speak && was.0 != is.0 {
            self.stage.play(if is.0 { Demo::Free } else { Demo::Hold }, now);
        }
        if self.step == Step::Commands && was.1 != is.1 {
            self.stage.play(if playing == Demo::Undo { Demo::Undo } else { Demo::Line }, now);
        }
        if self.step == Step::Commands && was.2 != is.2 {
            self.stage.play(Demo::Um, now);
        }
        if self.step == Step::Rewrite && (was.3 != is.3 || was.4 != is.4) {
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
            slang: s.slang.clone(),
        }
    }

    fn go(&mut self, w: &mut Window, step: Step, now: Duration) {
        w.rename(); // a name may still be in its box
        self.step = step;
        let demos = self.plays(w, step);
        self.stage = Stage::new(demos, self.still, now);
        self.playing = demos.first().copied().unwrap_or(Demo::Hold);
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
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), 300.0), Sense::hover());
        let now = Self::now(ui);
        let key_name = &w.s.binds.first().map(|b| b.key).or(Hotkey::first(0)).map_or(String::new(), |k| k.shown());
        let under = Rect::from_min_max(pos2(all.left(), all.bottom() - 64.0), pos2(all.right(), all.bottom() - 20.0));
        let keyed = self.step == Step::Speak;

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
            let named = |all: &[(Demo, &'static str)]| all.iter().map(|&(d, label)| (d, tr(label), false)).collect::<Vec<_>>();
            let labels: Vec<(Demo, &str, bool)> = match self.step {
                Step::Commands => named(&[(Demo::Line, "New line"), (Demo::Um, "Um"), (Demo::Undo, "Undo that")]),
                Step::Words => named(&[(Demo::Name, "A name"), (Demo::Snippet, "A snippet"), (Demo::Own, "Yours")]),
                // The sets themselves, those that are on with a tick.
                Step::Slang => sets_of(slang_lang(&w.s, self.slang))
                    .iter()
                    .filter_map(|&d| match d {
                        Demo::Slang(i) => Some((d, tr(SETS[i].name), w.s.slang.is_on(&SETS[i]))),
                        _ => None,
                    })
                    .collect(),
                _ => named(&[(Demo::Friendlier, "Friendlier"), (Demo::Shorter, "Shorter"), (Demo::English, "In English")]),
            };
            chips = lay_chips(ui, under, labels);
            if let Some(chip) = chips.iter().find(|c| c.r.clicked()) {
                self.stage.play(chip.plays, now);
            }
        }

        let v = self.stage.view(&self.options(w), now);
        if v.moving {
            ui.ctx().request_repaint_after(FRAME);
        }
        self.playing = v.demo;
        let p = ui.painter().with_clip_rect(all.intersect(ui.clip_rect()));
        p.rect_filled(all, 0.0, NIGHT);
        let box_bottom = paper(&p, all, &v, accent(ui));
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
        paint_chips(&p, chips, v.demo);
    }

    // ---- The tour ----

    fn tour(&mut self, w: &mut Window, ui: &mut Ui) {
        let step = self.step;
        let c = colors(ui);
        let key = w.s.binds.first().map(|b| b.key).or(Hotkey::first(0)).map_or(String::new(), |k| k.shown());
        let (title, subtitle) = match step {
            Step::Speak => (tr("Hold, speak, let go"), fill("Hold {key} in any app and talk. Your words are typed when you let go. With hands-free on, two quick taps do it too.", &[("key", &key)])),
            Step::Commands => (tr("Say the line breaks too"), tr("“New line”, “new paragraph” and “undo that” do what they say. “Um” can be left out.").into()),
            Step::Words => (tr("Teach it your words"), tr("Names it should know, and short phrases that stand for longer texts. Add one of yours.").into()),
            Step::Slang => (tr("It knows your slang"), tr("Ready lists for the way you talk, so that these words are heard and spelled right. Switch on the ones that are yours.").into()),
            Step::Rewrite => (tr("Rewrite with AI"), tr("End with a request, and call it any name you like: Hovirka, Jarvis, Max.").into()),
            Step::All => (tr("Everything it can do"), tr("Most of it is off until you want it. Click one to set it up.").into()),
        };
        centered(ui, title, FontId::new(22.0, bold()), c.text, 500.0);
        ui.add_space(8.0);
        centered(ui, &subtitle, FontId::proportional(14.0), c.quiet, 450.0);
        ui.add_space(14.0);
        match step {
            Step::Speak => self.key_card(w, ui),
            Step::Commands => card(ui, |ui| {
                self.commands_chosen |= switch_row(ui, &mut w.s.commands, tr("Spoken commands"));
                line(ui);
                self.fillers_chosen |= switch_row(ui, &mut w.s.fillers, tr("Leave out “um”"));
            }),
            Step::Words => self.snippet_card(w, ui),
            Step::Slang => self.slang_card(w, ui),
            Step::Rewrite => self.rewrite_card(w, ui),
            Step::All => {
                let elsewhere = w.guide(ui);
                ui.add_space(12.0);
                let note = if elsewhere { tr("It’s in the tray panel, under the last text.") } else { tr("You’ll find this list again in the settings, under Help.") };
                centered(ui, note, FontId::proportional(12.5), c.quiet, 500.0);
            }
        }
        if let Some(p) = &w.problem {
            ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
        }

        ui.add_space((ui.available_height() - 32.0 - 18.0).max(14.0));
        self.footer(w, ui);
    }

    /// "Skip to the list", a dot for each step, and the buttons.
    fn footer(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        let steps = Self::steps(w);
        let at = steps.iter().position(|s| *s == self.step).unwrap_or(0);
        let last = at + 1 == steps.len();
        let (footer, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
        let now = Self::now(ui);
        let mut to = None;
        let mut left = ui.new_child(UiBuilder::new().max_rect(footer).layout(Layout::left_to_right(Align::Center)));
        if !last && link(&mut left, tr("Skip to the list")).clicked() {
            to = Some(Step::All);
        }
        // The dots, the current one longer.
        let n = (steps.len() - 1) as f32;
        let mut x = footer.center().x - (16.0 + n * 7.0 + n * 7.0) / 2.0;
        for (i, &step) in steps.iter().enumerate() {
            let width = if i == at { 16.0 } else { 7.0 };
            let dot = Rect::from_min_size(pos2(x, footer.center().y - 3.5), vec2(width, 7.0));
            let r = ui.interact(dot.expand2(vec2(3.5, 12.0)), egui::Id::unique(("dot", step as u8)), Sense::click());
            ui.painter().rect_filled(dot, 3.5, if i == at { accent(ui) } else { c.quiet.gamma_multiply(if r.hovered() { 0.8 } else { 0.45 }) });
            if r.has_focus() {
                ui.painter().rect_stroke(dot.expand(3.0), 6.5, Stroke::new(2.0, accent(ui)), StrokeKind::Outside);
            }
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == at, fill("Step {n}", &[("n", &(i + 1).to_string())])));
            if r.clicked() {
                to = Some(step);
            }
            x += width + 7.0;
        }
        let mut right = ui.new_child(UiBuilder::new().max_rect(footer).layout(Layout::right_to_left(Align::Center)));
        if accent_button(&mut right, if last { tr("Done") } else { tr("Next") }, true).clicked() {
            match steps.get(at + 1) {
                Some(&next) => to = Some(next),
                None => right.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        if at > 0 && right.add(egui::Button::new(tr("Back")).min_size(vec2(0.0, 32.0))).clicked() {
            to = Some(steps[at - 1]);
        }
        if let Some(step) = to {
            self.go(w, step, now);
            ui.ctx().request_repaint();
        }
    }

    /// The user's first language, with its key and whether it's ready, and hands-free.
    fn key_card(&mut self, w: &mut Window, ui: &mut Ui) {
        let (Some(b), Some(model)) = (w.s.binds.first().cloned(), w.s.models().first().copied()) else { return };
        card(ui, |ui| {
            row(ui, |ui| {
                // The key can be chosen right here.
                w.key_button(ui, Slot::Lang(0));
                w.reset_link(ui, Slot::Lang(0));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(m) = model {
                        w.status(ui, m, false);
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(tr(langs::name(&b.lang).unwrap_or("?"))).truncate());
                    });
                });
            });
            w.key_note(ui, Slot::Lang(0));
            line(ui);
            switch_row(ui, &mut w.s.hands_free, tr("Hands-free"));
        });
    }

    fn snippet_card(&mut self, w: &mut Window, ui: &mut Ui) {
        card(ui, |ui| {
            ui.add_space(5.0);
            row(ui, |ui| {
                let typed = (self.phrase.clone(), self.full.clone());
                ui.add(field(&mut self.phrase, tr("my address"), 130.0).id(egui::Id::unique("phrase")));
                ui.label("→");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let new = format!("{}\n{}", self.phrase, self.full);
                    let can = snippets::entry(&self.phrase, &self.full).is_some() && self.added != new;
                    if ui.add_enabled(can, egui::Button::new(tr("Add")).min_size(vec2(0.0, 32.0))).clicked() {
                        self.add(w, Self::now(ui));
                    }
                    let width = ui.available_width();
                    ui.add(field(&mut self.full, tr("12 Garden Street, Kyiv"), width).id(egui::Id::unique("full")));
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
        let Some(entry) = snippets::entry(&self.phrase, &self.full) else { return };
        w.s.snippets.extend(words::lines(&entry));
        self.added = format!("{}\n{}", self.phrase, self.full);
        self.stage.play(Demo::Own, now);
    }

    /// The set that is playing, with its switch; a choice of language if there are two; and all its words.
    fn slang_card(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        let langs = slang_langs(&w.s);
        let Some(lang) = slang_lang(&w.s, self.slang) else { return };
        let playing = match self.playing {
            Demo::Slang(i) if SETS[i].lang == lang => i,
            _ => match sets_of(Some(lang)).first() {
                Some(&Demo::Slang(i)) => i,
                _ => return,
            },
        };
        let set: &'static Set = &SETS[playing];
        card(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
            let mut right = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::right_to_left(Align::Center)));
            let mut on = w.s.slang.is_on(set);
            if switch(&mut right, &mut on, tr("Use this set")) {
                w.s.slang.switch(set, on);
                self.stage.play(Demo::Slang(playing), Self::now(ui));
                ui.ctx().request_repaint();
            }
            let room = rect.with_max_x(right.min_rect().left() - 14.0);
            let mut left = ui.new_child(UiBuilder::new().max_rect(room).layout(Layout::top_down(Align::Min)));
            left.spacing_mut().item_spacing.y = 1.0;
            left.add_space(9.0);
            left.label(RichText::new(tr(set.name)).family(bold()));
            left.add(egui::Label::new(RichText::new(set.few(&w.s.slang)).size(12.5).color(c.quiet)).truncate());
            line(ui);
            row(ui, |ui| {
                if langs.len() > 1 {
                    let names: Vec<&str> = langs.iter().map(|l| tr(langs::name(l).unwrap_or(l))).collect();
                    let chosen = langs.iter().position(|l| *l == lang).unwrap_or(0);
                    if let Some(i) = segments(ui, &names, chosen) {
                        self.slang = Some(langs[i]);
                        if let Some(&first) = sets_of(self.slang).first() {
                            self.stage.play(first, Self::now(ui));
                            ui.ctx().request_repaint();
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("All the words…")).clicked() && w.real() {
                        w.problem = open_tab(&format!("words:{}", set.id)).err();
                    }
                });
            });
        });
    }

    fn rewrite_card(&mut self, w: &mut Window, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            row(ui, |ui| {
                let services = [
                    "Claude", // not translated
                    "GPT",    // not translated
                    tr("Other server"),
                ];
                if let Some(i) = segments(ui, &services, w.s.service as usize) {
                    w.s.service = Service::ALL[i];
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Set it up…")).clicked() && w.real() {
                        w.problem = open_tab("ai").err();
                    }
                });
            });
            row(ui, |ui| {
                ui.label(tr("Call it"));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let own = "Hovirka"; // not translated
                    if ui.add(field(&mut w.name, own, 150.0).id(egui::Id::unique("name"))).lost_focus() {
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
            ui.add(egui::Label::new(RichText::new(tr(note)).size(12.0).color(c.quiet)).wrap());
            ui.add_space(6.0);
        });
    }
}

/// The dictation key as egui knows it, if it does.
fn egui_key(name: &str) -> Option<egui::Key> {
    // not translated: the names of keys.
    Some(match name {
        "Right Ctrl" => egui::Key::ControlRight,
        "Right Alt" => egui::Key::AltRight,
        "Scroll Lock" => egui::Key::ScrollLock,
        _ => return egui::Key::from_name(name),
    })
}

/// A button on the stage for one of the things it plays, laid out before it's known what is played now.
pub(crate) struct Chip<T> {
    pub(crate) plays: T,
    label: &'static str,
    tick: bool,
    rect: Rect,
    text: Arc<egui::Galley>,
    pub(crate) r: egui::Response,
}

/// The buttons in a row in the middle of `under`: what each plays, its name, and whether it has a tick.
pub(crate) fn lay_chips<T>(ui: &Ui, under: Rect, labels: Vec<(T, &'static str, bool)>) -> Vec<Chip<T>> {
    let texts: Vec<_> = labels.into_iter().map(|(plays, label, tick)| (plays, label, tick, ui.painter().layout_no_wrap(label.into(), FontId::new(13.0, bold()), Color32::PLACEHOLDER))).collect();
    let wide = |text: f32, tick: bool| text + if tick { 44.0 } else { 30.0 };
    let width: f32 = texts.iter().map(|t| wide(t.3.size().x, t.2)).sum::<f32>() + 8.0 * texts.len().saturating_sub(1) as f32;
    let mut left = under.center().x - width / 2.0;
    (texts.into_iter())
        .map(|(plays, label, tick, text)| {
            let rect = Rect::from_min_size(pos2(left, under.top() + 6.0), vec2(wide(text.size().x, tick), 32.0));
            left = rect.right() + 8.0;
            let r = ui.interact(rect, egui::Id::unique(("chip", label)), Sense::click());
            Chip { plays, label, tick, rect, text, r }
        })
        .collect()
}

pub(crate) fn paint_chips<T: PartialEq>(p: &egui::Painter, chips: Vec<Chip<T>>, playing: T) {
    for Chip { plays, label, tick, rect, text, r } in chips {
        let on = plays == playing;
        let fill = if on { BLUE } else if r.hovered() { EDGE } else { CHIP };
        let color = if on { NIGHT } else { PAPER };
        p.rect(rect, 16.0, fill, Stroke::new(1.0, if on { BLUE } else { EDGE }), StrokeKind::Inside);
        if tick {
            let at = |x: f32, y: f32| pos2(rect.left() + 19.0 + x, rect.center().y + y);
            p.add(egui::Shape::line(vec![at(-4.0, 0.5), at(-1.5, 3.0), at(4.0, -3.0)], Stroke::new(1.8, color)));
        }
        let shift = if tick { 7.0 } else { 0.0 };
        p.galley_with_override_text_color(rect.center() + vec2(shift, 0.0) - text.size() / 2.0, text, color);
        if r.has_focus() {
            p.rect_stroke(rect.expand(3.0), 19.0, Stroke::new(2.0, BLUE), StrokeKind::Outside);
        }
        let said = if tick { format!("{label}, {}", tr("On")) } else { label.to_string() };
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, &said));
    }
}

/// The program's text box with its cursor, the slang in it marked. Returns its bottom.
fn paper(p: &egui::Painter, all: Rect, v: &View, cursor: Color32) -> f32 {
    let mut job = LayoutJob::default();
    job.wrap.max_width = 332.0;
    job.wrap.max_rows = 4;
    let format = |slang: bool| {
        let font = if slang { FontId::new(15.0, bold()) } else { FontId::proportional(15.0) };
        TextFormat { font_id: font, color: if slang { SLANG_INK } else { INK }, line_height: Some(22.0), ..Default::default() }
    };
    let mut from = 0;
    for mark in &v.marks {
        job.append(&v.typed[from..mark.start], 0.0, format(false));
        job.append(&v.typed[mark.clone()], 0.0, format(true));
        from = mark.end;
    }
    job.append(&v.typed[from..], 0.0, format(false));
    let text = p.layout_job(job);
    let rect = Rect::from_min_size(pos2(all.center().x - 180.0, all.top() + 22.0), vec2(360.0, (text.size().y + 24.0).max(68.0)));
    p.rect_filled(rect, 9.0, PAPER);
    let at = rect.min + vec2(14.0, 12.0);
    let end = text.pos_from_cursor(egui::text::CCursor::new(v.typed.chars().count()));
    p.galley(at, text, INK);
    let caret = Rect::from_min_size(at + vec2(end.left() + 1.0, end.top() + 2.0), vec2(2.0, 18.0));
    p.rect_filled(caret, 0.0, cursor);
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
    let y = top + high + 6.0 + 12.0;
    p.galley(pos2(all.center().x, top), words, PAPER);

    let small = |text: &str, color| p.layout_no_wrap(text.into(), FontId::proportional(13.0), color);
    let (lang, key) = (small(v.lang, PALE), small(key, if v.loud >= 0.2 { BLUE } else { PALE }));
    let left = all.center().x - (lang.size().x + 12.0 + 200.0 + 12.0 + key.size().x) / 2.0;
    let from = left + lang.size().x + 12.0;
    p.galley(pos2(left, y - lang.size().y / 2.0), lang, PALE);
    p.galley(pos2(from + 212.0, y - key.size().y / 2.0), key, PALE);
    wave(p, pos2(from, y), v.loud, now);
}

/// The wave, 200 wide from `left`, fading at its ends.
fn wave(p: &egui::Painter, left: Pos2, loud: f32, now: Duration) {
    // Its remainder, as a computer may be on for weeks.
    let t = (now.as_millis() % 3_600_000) as f32;
    let points = (0..=60)
        .map(|i| {
            let x = i as f32 / 60.0;
            let envelope = (std::f32::consts::PI * x).sin().max(0.0).powf(1.6);
            let swing = 0.75 * (x * 21.0 - t / 90.0).sin() + 0.25 * (x * 9.0 + t / 140.0).sin();
            left + vec2(x * 200.0, -envelope * loud * 10.0 * swing)
        })
        .collect();
    let stroke = egui::epaint::PathStroke::new_uv(2.0, |r, at| {
        let x = (at.x - r.left()) / r.width();
        BLUE.gamma_multiply((x.min(1.0 - x) / 0.2).clamp(0.0, 1.0))
    });
    p.add(egui::Shape::line(points, stroke));
}

/// A paragraph in the middle, no wider than `width`.
pub(crate) fn centered(ui: &mut Ui, text: &str, font: FontId, color: Color32, width: f32) {
    let mut job = LayoutJob::simple(text.into(), font, color, width.min(ui.available_width()));
    job.halign = Align::Center;
    let galley = ui.painter().layout_job(job);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), galley.size().y), Sense::hover());
    ui.painter().galley(pos2(r.center().x, r.top()), galley, color);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::talk::Scene;
    use crate::keys::Bind;
    use crate::settings;
    use crate::settings_window::style;
    use crate::slang::Chosen;
    use crate::tr::Ui as Speaks;

    struct Drawn {
        w: Window,
        show: Show,
        ctx: egui::Context,
        time: f64,
        /// Every text of the last frame.
        texts: Vec<String>,
    }

    /// A window on these settings, drawn without a screen. Nothing is saved: only the app's own loop does that.
    fn window(mode: Mode, s: Settings) -> Drawn {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(mode);
        w.take(s);
        let mut show = w.show.take().unwrap();
        show.still = false;
        show.stage = Stage::new(&[Demo::Hold, Demo::Free], false, Duration::ZERO);
        Drawn { w, show, ctx, time: 0.0, texts: Vec::new() }
    }

    fn texts_in(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(all) => all.iter().for_each(|s| texts_in(s, out)),
            _ => {}
        }
    }

    impl Drawn {
        /// One frame, `later` seconds after the last. Returns how far right anything reached.
        fn draw(&mut self, later: f64, events: Vec<egui::Event>) -> f32 {
            self.time += later;
            let size = if self.w.mode == Mode::News { vec2(560.0, 795.0) } else { vec2(600.0, 656.0) };
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)), time: Some(self.time), events, focused: true, ..Default::default() };
            let mut right = 0.0;
            let out = self.ctx.run_ui(input, |ui| {
                self.show.draw(&mut self.w, ui);
                right = ui.min_rect().right();
            });
            self.texts.clear();
            out.shapes.iter().for_each(|s| texts_in(&s.shape, &mut self.texts));
            right
        }

        fn view(&mut self) -> View {
            self.show.stage.view(&self.show.options(&self.w), Duration::from_secs_f64(self.time))
        }
    }

    fn key(key: egui::Key, pressed: bool) -> egui::Event {
        egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
    }

    /// The language with the longest name, a long name for the app, and the key with the longest name. With one that has
    /// sets of slang too.
    fn long() -> Settings {
        let lang = langs::all().into_iter().max_by_key(|l| l.1.len()).unwrap().0;
        let key = |name: &str| Hotkey { with: 15, code: Hotkey::named(name).unwrap().code };
        let binds = vec![Bind { key: key("Numpad 0"), lang: lang.into() }, Bind { key: key("Numpad 1"), lang: "uk".into() }, Bind { key: key("Numpad 2"), lang: "en".into() }];
        Settings { binds, name: "Найдовше-імʼя-яке-можна-придумати".repeat(4), ..settings::get() }
    }

    #[test]
    fn every_step_and_the_news_fit_their_window() {
        for (speaks, service) in Speaks::ALL.into_iter().flat_map(|u| Service::ALL.map(|s| (u.0, s))) {
            tr::set(speaks);
            let mut d = window(Mode::Tour, Settings { service, ..long() });
            for step in STEPS {
                d.show.go(&mut d.w, step, Duration::from_secs_f64(d.time));
                for &demo in d.show.plays(&d.w, d.show.step) {
                    d.show.stage.play(demo, Duration::from_secs_f64(d.time));
                    (d.show.phrase, d.show.full) = ("довга фраза ".repeat(20), "є\n".repeat(200));
                    for later in [0.0, 1.0, 5.0, 30.0] {
                        assert!(d.draw(later, vec![]) <= 600.0, "{speaks:?} {step:?} {demo:?}");
                    }
                }
                assert!(d.draw(1.0, vec![]) <= 600.0 && d.show.step == step, "{speaks:?} {step:?}");
            }
            let mut d = window(Mode::News, long());
            d.draw(0.0, vec![]);
            for scene in Scene::ALL {
                d.show.play.play(scene, Duration::from_secs_f64(d.time));
                for later in [1.0, 1.5, 0.1, 1.0, 10.0] {
                    assert!(d.draw(later, vec![]) <= 560.0, "{speaks:?} {scene:?}");
                }
            }
        }
    }

    /// Names, keys, and the words the sets of slang have in Latin letters.
    const NAMES: [&str; 14] = ["Hovirka", "UK", "Claude", "GPT", "API", "Anthropic", "OpenAI", "GitHub", "Telegram", "Ctrl", "Option", "Jarvis", "Max", "EN"];
    /// Said by the other files of these windows, which have tables of their own.
    const OTHERS: [&str; 6] = ["Ready", "Download", "Downloading", "Try again", "Reset", "Waiting for the download"];

    fn english(text: &str) -> bool {
        // A set's own words, some of them written in Latin letters.
        if SETS.iter().any(|set| set.few(&Chosen::NONE) == text) {
            return false;
        }
        let mut left = text.to_string();
        NAMES.iter().for_each(|n| left = left.replace(n, ""));
        !OTHERS.iter().any(|o| left.starts_with(o)) && left.chars().any(|c| c.is_ascii_alphabetic())
    }

    #[test]
    fn nothing_stays_in_english_in_ukrainian() {
        tr::set(Speaks::Ukrainian);
        let binds = vec![Bind { key: Hotkey::named("Right Ctrl").or(Hotkey::first(0)).unwrap(), lang: "uk".into() }];
        let s = Settings { binds, name: String::new(), service: Service::Claude, slang: Chosen::NONE, ..settings::get() };
        let mut d = window(Mode::Tour, s.clone());
        for step in STEPS {
            d.show.go(&mut d.w, step, Duration::from_secs_f64(d.time));
            // The sentence of the English request is in English on purpose.
            for &demo in d.show.plays(&d.w, d.show.step).iter().filter(|d| **d != Demo::English) {
                d.show.stage.play(demo, Duration::from_secs_f64(d.time));
                for later in [0.0, 1.5, 30.0] {
                    d.draw(later, vec![]);
                    let found: Vec<&String> = d.texts.iter().filter(|t| english(t)).collect();
                    assert!(found.is_empty() || demo == Demo::Name, "{step:?} {demo:?}: {found:?}");
                }
            }
            d.draw(1.0, vec![]);
            let found: Vec<&String> = d.texts.iter().filter(|t| english(t) && !t.contains("GitHub")).collect();
            assert!(found.is_empty(), "{step:?}: {found:?}");
        }
        let mut d = window(Mode::News, s);
        d.draw(0.0, vec![]);
        // In the one between them, the others speak English on purpose.
        for scene in [Scene::Sides, Scene::Summary] {
            d.show.play.play(scene, Duration::from_secs_f64(d.time));
            d.draw(0.0, vec![]);
            d.draw(30.0, vec![]);
            let found: Vec<&String> = d.texts.iter().filter(|t| english(t)).collect();
            assert!(found.is_empty(), "{scene:?}: {found:?}");
        }
    }

    #[test]
    fn slang_is_a_step_only_for_who_has_sets() {
        assert!(SLANG.iter().all(|d| matches!(d, Demo::Slang(_))));
        for lang in ["uk", "en"] {
            let of: Vec<&str> = sets_of(Some(lang)).iter().filter_map(|d| match d { Demo::Slang(i) => Some(SETS[*i].lang), _ => None }).collect();
            assert!(!of.is_empty() && of.iter().all(|l| *l == lang) && of.len() == SETS.iter().filter(|s| s.lang == lang).count());
        }
        let bind = |lang: &str| Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: lang.into() }], ..settings::get() };
        let mut d = window(Mode::Tour, bind("de"));
        assert_eq!(Show::steps(&d.w).len(), 5);
        d.w.s = bind("en");
        assert_eq!(Show::steps(&d.w).len(), 6);
        // The language goes while its step is shown.
        d.show.go(&mut d.w, Step::Slang, Duration::ZERO);
        d.draw(0.0, vec![]);
        d.w.s = bind("de");
        d.draw(0.1, vec![]);
        assert_eq!(d.show.step, Step::Rewrite);
    }

    #[test]
    fn the_key_is_held_by_space_and_by_itself() {
        // Macs have a tour of their own, and other names for the modifiers.
        let (name, real) = if cfg!(target_os = "macos") { ("F9", egui::Key::F9) } else { ("Right Ctrl", egui::Key::ControlRight) };
        let s = Settings { binds: vec![Bind { key: Hotkey::named(name).unwrap(), lang: "en".into() }], ..settings::get() };
        let mut d = window(Mode::Tour, s);
        d.draw(0.0, vec![]);
        for held in [egui::Key::Space, real] {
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
        d.show.go(&mut d.w, Step::Commands, Duration::ZERO);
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
    fn the_news_play_a_conversation() {
        tr::set(Speaks::English);
        let mut d = window(Mode::News, Settings { hands_free: false, ..settings::get() });
        d.draw(0.0, vec![]);
        // What is switched elsewhere doesn't interrupt them.
        d.w.s.hands_free = true;
        let shows = |d: &Drawn, text: &str| d.texts.iter().any(|t| t == text);
        let (mut sides, mut tongues, mut summary) = (false, false, false);
        for _ in 0..300 {
            d.draw(0.1, vec![]);
            sides |= shows(&d, "The main screen is ready.");
            tongues |= shows(&d, "ES");
            summary |= shows(&d, "Made by AI");
        }
        assert!(sides && tongues && summary && shows(&d, "Send the mockups on Thursday"));
    }

    #[test]
    fn the_first_step_follows_its_switch() {
        let mut d = window(Mode::Tour, Settings { hands_free: false, ..settings::get() });
        d.draw(0.0, vec![]);
        for (on, demo) in [(true, Demo::Free), (false, Demo::Hold)] {
            d.w.s.hands_free = on;
            d.draw(1.0, vec![]);
            assert_eq!(d.view().demo, demo);
        }
    }

    #[test]
    fn add_makes_a_snippet() {
        let mut d = window(Mode::Tour, Settings { snippets: Vec::new(), ..settings::get() });
        (d.show.phrase, d.show.full) = (" my address ".into(), "Kyiv,\nUkraine".into());
        d.show.add(&mut d.w, Duration::ZERO);
        assert_eq!(d.w.s.snippets, [r"my address = Kyiv,\nUkraine"]);
    }
}
