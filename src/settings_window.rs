//! The app's windows on Windows and Linux, each a process of its own: the settings (`--settings`), the first-run
//! setup (`--setup`) and the small panel by the tray icon (`--panel`). macOS has native ones instead.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Align, Color32, ComboBox, CornerRadius, FontData, FontFamily, FontId, Frame, Layout, Margin, PopupCloseBehavior, Pos2, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextStyle, Theme, Ui, Vec2, pos2, vec2};

use crate::keys::{Bind, HOTKEYS};
use crate::langs::{self, Model};
use crate::platform::{Access, Permission, SETTINGS_TITLE};
use crate::settings::{self, Settings};
use crate::{audio, cloud, learn, models, platform, words};

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Settings,
    Setup,
    Panel,
    /// What the app can do, shown and to be tried.
    Tour,
    /// What this version brought.
    News,
}

/// Opens another of the app's windows, from any of its processes.
#[allow(dead_code)]
pub fn open(arg: &str) -> Result<(), String> {
    std::env::current_exe().and_then(|e| std::process::Command::new(e).arg(arg).spawn()).map(|_| ()).map_err(|e| format!("Can't open the window: {e}"))
}

pub fn run(mode: Mode) -> Result<(), String> {
    let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
    let size = match mode {
        Mode::Settings => [560.0, 660.0],
        Mode::Setup => [600.0, 580.0],
        Mode::Panel => [PANEL_WIDTH, 360.0],
        Mode::Tour => [600.0, 640.0],
        Mode::News => [560.0, 830.0],
    };
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_resizable(false).with_maximize_button(false).with_icon(icon).with_app_id("hovirka");
    if mode == Mode::Panel {
        // Like the system's own flyouts: no frame, above the others, gone when you click elsewhere.
        viewport = viewport.with_decorations(false).with_always_on_top().with_taskbar(false).with_title("Hovirka");
    } else {
        viewport = viewport.with_title(SETTINGS_TITLE);
    }
    let options = eframe::NativeOptions { viewport, centered: mode != Mode::Panel, ..Default::default() };
    eframe::run_native(SETTINGS_TITLE, options, Box::new(move |cc| {
        style(&cc.egui_ctx);
        Ok(Box::new(Window::new(mode)))
    }))
    .map_err(|e| e.to_string())
}

const ICON: &[u8] = include_bytes!("../res/icon.png");
/// The box for the user's own words.
const WORDS: &str = "own words";
/// The box in the panel for correcting the last text.
const LAST: &str = "last text";
const SNIPPETS_EXAMPLE: &str = "my signature = Best regards,\\nOlena";
/// Programs go by another name on each system.
const RULES_EXAMPLE: &str = if cfg!(windows) {
    "telegram = no-period, lowercase"
} else if cfg!(target_os = "macos") {
    "Telegram = no-period, lowercase"
} else {
    "TelegramDesktop = no-period, lowercase"
};
const PANEL_WIDTH: f32 = 340.0;
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// The system's accent blue, for whatever is switched on, chosen or in progress.
const ACCENT: Color32 = Color32::from_rgb(0x00, 0x67, 0xC0);

struct Colors {
    page: Color32,
    card: Color32,
    line: Color32,
    control: Color32,
    hover: Color32,
    text: Color32,
    quiet: Color32,
    good: Color32,
    bad: Color32,
    mark: Color32,
}

const DARK: Colors = Colors {
    page: Color32::from_rgb(0x20, 0x20, 0x20),
    card: Color32::from_rgb(0x2B, 0x2B, 0x2B),
    line: Color32::from_rgb(0x3A, 0x3A, 0x3A),
    control: Color32::from_rgb(0x37, 0x37, 0x37),
    hover: Color32::from_rgb(0x45, 0x45, 0x45),
    text: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    quiet: Color32::from_rgb(0xC5, 0xC5, 0xC5),
    good: Color32::from_rgb(0x6C, 0xCB, 0x5F),
    bad: Color32::from_rgb(0xFF, 0x99, 0xA4),
    mark: Color32::from_rgb(0x3A, 0x3A, 0x3C),
};

const LIGHT: Colors = Colors {
    page: Color32::from_rgb(0xF3, 0xF3, 0xF3),
    card: Color32::from_rgb(0xFF, 0xFF, 0xFF),
    line: Color32::from_rgb(0xE5, 0xE5, 0xE5),
    control: Color32::from_rgb(0xFB, 0xFB, 0xFB),
    hover: Color32::from_rgb(0xF0, 0xF0, 0xF0),
    text: Color32::from_rgb(0x1A, 0x1A, 0x1A),
    quiet: Color32::from_rgb(0x5D, 0x5D, 0x5D),
    good: Color32::from_rgb(0x0F, 0x7B, 0x0F),
    bad: Color32::from_rgb(0xC4, 0x2B, 0x1C),
    mark: Color32::from_rgb(0x1C, 0x1C, 0x1E),
};

fn colors(ui: &Ui) -> &'static Colors {
    if ui.visuals().dark_mode { &DARK } else { &LIGHT }
}

fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// The system's own font, and colors like the system's, for the light and the dark theme.
fn style(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut families = [(FontFamily::Proportional, platform::UI_FONTS.0), (bold(), platform::UI_FONTS.1)].map(|(family, path)| {
        let name = path.to_string();
        // What the font lacks comes from the built-in ones.
        let mut list = fonts.families[&FontFamily::Proportional].clone();
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(name.clone(), Arc::new(FontData::from_owned(data)));
            list.insert(0, name);
        }
        (family, list)
    });
    for (family, list) in &mut families {
        fonts.families.insert(family.clone(), std::mem::take(list));
    }
    ctx.set_fonts(fonts);

    for (theme, c) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            for (style, size) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.0)] {
                s.text_styles.insert(style, FontId::proportional(size));
            }
            s.text_styles.insert(TextStyle::Heading, FontId::new(14.0, bold()));
            s.spacing.item_spacing = vec2(10.0, 8.0);
            s.spacing.button_padding = vec2(12.0, 5.0);
            s.spacing.interact_size.y = 32.0;
            s.spacing.combo_height = 280.0;
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.panel_fill = c.page;
            v.window_fill = c.card;
            v.window_stroke = Stroke::new(1.0, c.line);
            v.menu_corner_radius = CornerRadius::same(8);
            v.extreme_bg_color = c.control;
            v.selection.bg_fill = ACCENT;
            v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
            v.error_fg_color = c.bad;
            v.override_text_color = Some(c.text);
            let w = &mut v.widgets;
            for (w, fill) in [(&mut w.inactive, c.control), (&mut w.hovered, c.hover), (&mut w.active, c.hover), (&mut w.open, c.hover)] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.bg_stroke = Stroke::new(1.0, c.line);
                w.fg_stroke = Stroke::new(1.5, c.text);
                w.corner_radius = CornerRadius::same(5);
                w.expansion = 0.0;
            }
            w.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
        });
    }
}

// ---- Pieces ----

/// The app's mark: a voice wave in brackets, on a dark rounded square.
fn mark(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let c = colors(ui);
    ui.painter().rect_filled(rect, size * 0.23, c.mark);
    glyph(ui.painter(), rect.shrink(size * 0.19), Color32::WHITE, size / 24.0 * 0.9);
}

/// The icon's lines, drawn in a 24 by 24 grid scaled to `r`.
fn glyph(p: &egui::Painter, r: egui::Rect, color: Color32, width: f32) {
    let at = |x: f32, y: f32| pos2(r.left() + x / 24.0 * r.width(), r.top() + y / 24.0 * r.height());
    let stroke = Stroke::new(width.max(1.2), color);
    for side in [[(7.0, 5.0), (5.0, 5.0), (5.0, 19.0), (7.0, 19.0)], [(17.0, 5.0), (19.0, 5.0), (19.0, 19.0), (17.0, 19.0)]] {
        p.add(egui::Shape::line(side.iter().map(|&(x, y)| at(x, y)).collect(), stroke));
    }
    for i in 0..4 {
        let x = 8.0 + i as f32 * 2.0;
        let peak = if i % 2 == 0 { 9.2 } else { 14.8 };
        p.add(egui::epaint::QuadraticBezierShape::from_points_stroke([at(x, 12.0), at(x + 1.0, peak), at(x + 2.0, 12.0)], false, Color32::TRANSPARENT, stroke));
    }
}

/// A heading above a group, as in the system's settings.
fn section(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.add_space(4.0);
        ui.label(RichText::new(title).heading());
    });
}

/// A group of rows.
fn card<R>(ui: &mut Ui, contents: impl FnOnce(&mut Ui) -> R) -> R {
    let c = colors(ui);
    Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::symmetric(14, 6)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        contents(ui)
    })
    .inner
}

/// One row of a group, at least 44 points high.
fn row(ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(vec2(ui.available_width(), 44.0), Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.set_min_height(44.0);
        contents(ui)
    });
}

fn line(ui: &mut Ui) {
    let c = colors(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, c.line));
}

fn quiet(ui: &mut Ui, text: &str) -> Response {
    let c = colors(ui).quiet;
    ui.label(RichText::new(text).size(12.5).color(c))
}

fn caption(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    // Not a horizontal line, where a long one wouldn't wrap evenly.
    Frame::new().inner_margin(Margin::symmetric(4, 0)).show(ui, |ui| quiet(ui, text));
}

fn accent_button(ui: &mut Ui, text: &str, enabled: bool) -> Response {
    let b = egui::Button::new(RichText::new(text).color(Color32::WHITE)).fill(ACCENT).stroke(Stroke::NONE).min_size(vec2(0.0, 32.0));
    ui.add_enabled(enabled, b)
}

/// Closer lines for the lists that open.
fn compact(ui: &mut Ui) {
    ui.spacing_mut().item_spacing.y = 2.0;
    ui.spacing_mut().interact_size.y = 28.0;
    ui.spacing_mut().button_padding = vec2(10.0, 4.0);
}

/// A switch like the system's. True if it was changed.
fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> bool {
    const SIZE: Vec2 = vec2(40.0, 20.0);
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(SIZE, Sense::click());
    let t = ui.ctx().animate_bool_responsive(r.id, *on);
    let p = ui.painter();
    let fill = c.card.lerp_to_gamma(ACCENT, t);
    p.rect_filled(rect, SIZE.y / 2.0, fill);
    if t < 1.0 {
        p.rect_stroke(rect, SIZE.y / 2.0, Stroke::new(1.0, c.quiet.gamma_multiply(1.0 - t)), StrokeKind::Inside);
    }
    let x = egui::lerp(rect.left() + SIZE.y / 2.0..=rect.right() - SIZE.y / 2.0, t);
    let knob = if *on { Color32::WHITE } else { c.quiet };
    p.circle_filled(pos2(x, rect.center().y), if r.hovered() { 7.0 } else { 6.0 }, knob);
    if r.has_focus() {
        p.rect_stroke(rect.expand(3.0), SIZE.y / 2.0 + 3.0, Stroke::new(2.0, ACCENT), StrokeKind::Outside);
    }
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *on, label));
    if r.clicked() {
        *on = !*on;
    }
    r.clicked()
}

/// A line with a label on the left and a switch on the right.
fn switch_row(ui: &mut Ui, on: &mut bool, title: &str) -> bool {
    let mut changed = false;
    row(ui, |ui| {
        ui.label(title);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| changed = switch(ui, on, title));
    });
    changed
}

/// A small × button.
fn cross(ui: &mut Ui) -> Response {
    let c = colors(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
    if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, 5.0, c.hover);
    }
    let stroke = Stroke::new(1.4, if r.hovered() { c.bad } else { c.quiet });
    let x = rect.shrink(9.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], stroke);
    ui.painter().line_segment([x.right_top(), x.left_bottom()], stroke);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove"));
    r
}

fn dot(ui: &mut Ui, color: Color32) {
    let (d, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
    ui.painter().circle_filled(d.center(), 4.0, color);
}

/// A key cap with the key's name.
fn keycap(ui: &mut Ui, name: &str) {
    let c = colors(ui);
    let galley = ui.painter().layout_no_wrap(name.to_string(), FontId::new(12.5, bold()), c.text);
    let size = galley.size() + vec2(16.0, 8.0);
    // The same width for every key, so the languages line up.
    let (r, _) = ui.allocate_exact_size(vec2(size.x.max(118.0), size.y), Sense::hover());
    ui.painter().rect(r, 5.0, c.control, Stroke::new(1.0, c.line), StrokeKind::Inside);
    ui.painter().galley(r.center() - galley.size() / 2.0, galley, c.text);
}

/// A switch with a line or two on what it does.
fn option_row(ui: &mut Ui, on: &mut bool, title: &str, note: &str) {
    switch_row(ui, on, title);
    note_below(ui, note);
}

/// The explanation under a row's title.
fn note_below(ui: &mut Ui, note: &str) {
    let c = colors(ui).quiet;
    ui.add(egui::Label::new(RichText::new(note).size(12.5).color(c)).wrap());
    ui.add_space(10.0);
}

/// A box for a list with one entry in each line. True if it was changed.
fn list_box(ui: &mut Ui, id: &str, text: &mut String, hint: &str) -> bool {
    card(ui, |ui| {
        ui.add_space(6.0);
        let edit = egui::TextEdit::multiline(text).id(egui::Id::unique(id)).desired_rows(3).desired_width(f32::INFINITY).hint_text(hint);
        let changed = ScrollArea::vertical().id_salt(id).max_height(120.0).show(ui, |ui| ui.add(edit)).inner.changed();
        ui.add_space(6.0);
        changed
    })
}

/// The first key that neither a language nor undoing has.
fn free_key(s: &Settings) -> Option<usize> {
    (0..HOTKEYS.len()).find(|&k| s.undo_key != Some(k) && s.binds.iter().all(|b| b.key != k))
}

// ---- Downloads ----

#[derive(Default)]
struct Download {
    bytes: AtomicU64,
    result: Mutex<Option<Result<(), String>>>,
}

// ---- The Claude key ----

/// What the window knows of the key in the system's store. The store can be slow, or ask the user first, so every
/// read and change of it is on a thread of its own, never one in each frame.
#[derive(Default)]
struct ApiKey {
    /// As typed, until it's saved.
    typed: String,
    /// Whether one is kept; None until the store has answered.
    saved: Option<bool>,
    /// The answer on its way.
    waiting: Option<Receiver<(bool, Result<(), String>)>>,
    problem: Option<String>,
}

impl ApiKey {
    /// Saves or removes the key, if asked, then looks whether there is one.
    fn ask_store(&mut self, change: Option<Option<String>>) {
        let (tx, rx) = channel();
        self.waiting = Some(rx);
        self.problem = None;
        std::thread::spawn(move || {
            let r = change.map_or(Ok(()), |v| platform::set_secret(cloud::Service::Claude.key(), v.as_deref()));
            _ = tx.send((platform::secret(cloud::Service::Claude.key()).is_some(), r));
        });
    }

    /// Takes in the store's answer, if it's there.
    fn hear(&mut self) {
        let Some((saved, r)) = self.waiting.as_ref().and_then(|w| w.try_recv().ok()) else { return };
        self.waiting = None;
        self.saved = Some(saved);
        match r {
            Ok(()) => self.typed.clear(),
            Err(e) => self.problem = Some(e),
        }
    }
}

struct Window {
    mode: Mode,
    key: ApiKey,
    s: Settings,
    mics: Vec<(String, String)>,
    langs: Vec<(&'static str, &'static str)>,
    search: String,
    /// The user's own words as typed, one in each line.
    words: String,
    /// The same for the snippets and the rules.
    snippets: String,
    rules: String,
    /// When the settings file that `s` comes from was written.
    saved: Option<SystemTime>,
    autostart: bool,
    downloads: HashMap<&'static str, Arc<Download>>,
    problem: Option<String>,
    permissions: Vec<Permission>,
    checked: Instant,
    /// The setup's step: the permissions (if the system has any), the languages, a try.
    step: usize,
    try_text: String,
    /// The panel: the last text and whether dictation is paused, from the running app.
    last: String,
    paused: bool,
    /// The panel: the last text as the user corrects it, and the entries that suggests.
    corrected: String,
    suggested: Vec<String>,
    /// The panel's height on screen.
    height: f32,
    frames: u32,
    was_focused: bool,
}

impl Window {
    fn new(mode: Mode) -> Window {
        let permissions = platform::permissions();
        let step = if permissions.iter().all(|p| p.access == Access::Granted) { 1 } else { 0 };
        let last = std::env::var("HOVIRKA_LAST_TEXT").unwrap_or_default();
        let s = settings::get();
        let mut key = ApiKey::default();
        // Only the settings show it.
        if mode == Mode::Settings {
            key.ask_store(None);
        }
        Window {
            mode,
            key,
            words: s.words.join("\n"),
            snippets: s.snippets.join("\n"),
            rules: s.rules.join("\n"),
            s,
            saved: None,
            mics: if mode == Mode::Panel { Vec::new() } else { audio::microphones() },
            langs: langs::all(),
            search: String::new(),
            autostart: platform::autostart(),
            downloads: HashMap::new(),
            problem: None,
            permissions,
            checked: Instant::now(),
            step,
            try_text: String::new(),
            corrected: last.clone(),
            last,
            suggested: Vec::new(),
            height: 0.0,
            paused: std::env::var_os("HOVIRKA_PAUSED").is_some(),
            frames: 0,
            was_focused: false,
        }
    }

    /// Takes in what was saved elsewhere meanwhile, so that saving from here doesn't undo it.
    fn reread(&mut self) {
        let saved = std::fs::metadata(settings::path()).and_then(|m| m.modified()).ok();
        if saved.is_none() || saved == self.saved {
            return;
        }
        let was = settings::get();
        if !settings::load() {
            return settings::use_for_now(was); // it couldn't be read just now
        }
        self.saved = saved;
        self.take(settings::get());
    }

    fn take(&mut self, s: Settings) {
        // A box keeps what is typed, with its empty lines, unless the list really changed.
        for (text, list) in [(&mut self.words, &s.words), (&mut self.snippets, &s.snippets), (&mut self.rules, &s.rules)] {
            if words::lines(text) != *list {
                *text = list.join("\n");
            }
        }
        self.s = s;
    }

    fn wanted(&self) -> Vec<Option<&'static Model>> {
        langs::models_for(&self.s.binds.iter().map(|b| b.lang.as_str()).collect::<Vec<_>>())
    }

    fn all_ready(&self) -> bool {
        let w = self.wanted();
        !w.is_empty() && w.iter().all(|m| m.is_some_and(|m| models::find(m).is_some()))
    }

    fn start_download(&mut self, m: &'static Model, ctx: &egui::Context) {
        let d = Arc::new(Download::default());
        self.downloads.insert(m.name, d.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = models::download(m, |n| {
                d.bytes.store(n, Relaxed);
                ctx.request_repaint();
            });
            *d.result.lock().unwrap() = Some(r);
            ctx.request_repaint();
        });
    }

    /// Whether the language is ready to use; downloads what's missing.
    fn status(&mut self, ui: &mut Ui, m: &'static Model, download: bool) {
        let c = colors(ui);
        if models::find(m).is_some() {
            ui.label(RichText::new("Ready").size(12.5).color(c.quiet));
            dot(ui, c.good);
            return;
        }
        let Some(d) = self.downloads.get(m.name).cloned() else {
            if download {
                self.start_download(m, ui.ctx());
            } else {
                quiet(ui, "Not downloaded");
            }
            return;
        };
        let result = d.result.lock().unwrap().clone();
        match result {
            Some(Err(e)) => {
                if ui.button("Try again").on_hover_text(&e).clicked() {
                    self.start_download(m, ui.ctx());
                }
                ui.label(RichText::new("Failed").size(12.5).color(c.bad)).on_hover_text(e);
            }
            // Deleted while the window was open.
            Some(Ok(())) => _ = self.downloads.remove(m.name),
            None => {
                let part = (d.bytes.load(Relaxed) as f32 / m.bytes as f32).min(1.0);
                quiet(ui, &format!("{:.0}%", part * 100.0));
                let (bar, r) = ui.allocate_exact_size(vec2(64.0, 4.0), Sense::hover());
                ui.painter().rect_filled(bar, 2.0, c.line);
                ui.painter().rect_filled(bar.with_max_x(bar.left() + bar.width() * part), 2.0, ACCENT);
                r.on_hover_text(format!("Downloading {} MB, once", m.bytes / 1_000_000));
            }
        }
    }

    /// A list with a search box, to add a language. Returns the one clicked.
    fn language_list(&mut self, ui: &mut Ui) -> Option<&'static str> {
        compact(ui);
        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search")).request_focus();
        let search = self.search.to_lowercase();
        let mut clicked = None;
        ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for &(code, name) in &self.langs {
                // A language that already has a key can't be added again.
                if self.s.binds.iter().any(|b| b.lang == code) || !name.to_lowercase().contains(&search) {
                    continue;
                }
                if ui.selectable_label(false, name).clicked() {
                    clicked = Some(code);
                }
            }
        });
        if clicked.is_some() {
            self.search.clear();
            ui.close();
        }
        clicked
    }

    fn key_box(&mut self, ui: &mut Ui, row: usize) {
        let old = self.s.binds[row].key;
        let mut key = old;
        ComboBox::from_id_salt(("key", row)).width(140.0).selected_text(HOTKEYS[key].name).show_ui(ui, |ui| {
            compact(ui);
            for (i, h) in HOTKEYS.iter().enumerate() {
                // The undo key can't also dictate.
                ui.add_enabled_ui(self.s.undo_key != Some(i), |ui| ui.selectable_value(&mut key, i, h.name));
            }
        });
        // One key can't mean two languages: they swap.
        if key != old {
            self.s.binds.iter_mut().filter(|b| b.key == key).for_each(|b| b.key = old);
            self.s.binds[row].key = key;
        }
    }

    /// The chosen languages, each with its status, its key and a way to remove it; then a way to add one.
    fn languages(&mut self, ui: &mut Ui) {
        let wanted = self.wanted();
        let mut remove = None;
        card(ui, |ui| {
            if wanted.is_empty() {
                row(ui, |ui| _ = quiet(ui, "No language yet. Add one to start."));
                line(ui);
            }
            for (i, model) in wanted.into_iter().enumerate() {
                row(ui, |ui| {
                    ui.label(langs::name(&self.s.binds[i].lang).unwrap_or("?"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if cross(ui).on_hover_text("Remove this language").clicked() {
                            remove = Some(i);
                        }
                        self.key_box(ui, i);
                        if let Some(m) = model {
                            self.status(ui, m, true);
                        }
                    });
                });
                line(ui);
            }
            row(ui, |ui| self.add_button(ui));
        });
        if let Some(i) = remove {
            self.s.binds.remove(i);
        }
    }

    fn add_button(&mut self, ui: &mut Ui) {
        let free = free_key(&self.s);
        let c = colors(ui);
        let text = RichText::new("+  Add a language").color(if ui.visuals().dark_mode { Color32::from_rgb(0x99, 0xEB, 0xFF) } else { ACCENT });
        let button = ui.add_enabled(free.is_some(), egui::Button::new(text).frame(false));
        if button.clicked() {
            self.search.clear();
        }
        // Nothing is added or downloaded before a language is chosen.
        egui::Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(220.0);
            if let (Some(lang), Some(key)) = (self.language_list(ui), free) {
                self.s.binds.push(Bind { key, lang: lang.into() });
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new("94 languages · 30 to 40 MB each").size(12.0).color(c.quiet));
        });
    }

    fn microphone(&mut self, ui: &mut Ui) {
        const DEFAULT: &str = "System default";
        let name = match &self.s.mic {
            None => DEFAULT,
            Some(id) => self.mics.iter().find(|m| m.0 == *id).map_or("Chosen microphone (not connected)", |m| &m.1),
        };
        row(ui, |ui| {
            ui.label("Microphone");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("microphone").width(280.0).truncate().selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.mic, None, DEFAULT);
                    for (id, name) in &self.mics {
                        ui.selectable_value(&mut self.s.mic, Some(id.clone()), name);
                    }
                });
            });
        });
    }

    fn undo_box(&mut self, ui: &mut Ui) {
        const NONE: &str = "None";
        let name = self.s.undo_key.map_or(NONE, |k| HOTKEYS[k].name);
        row(ui, |ui| {
            ui.label("Undo key");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ComboBox::from_id_salt("undo key").width(140.0).selected_text(name).show_ui(ui, |ui| {
                    compact(ui);
                    ui.selectable_value(&mut self.s.undo_key, None, NONE);
                    for (i, h) in HOTKEYS.iter().enumerate() {
                        let taken = self.s.binds.iter().any(|b| b.key == i);
                        ui.add_enabled_ui(!taken, |ui| ui.selectable_value(&mut self.s.undo_key, Some(i), h.name));
                    }
                });
            });
        });
        note_below(ui, "Press it to delete what was just dictated, if you haven't typed or clicked since. A Ctrl or Alt key acts when let go by itself.");
    }

    fn permission_rows(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        card(ui, |ui| {
            for (i, p) in self.permissions.iter().enumerate() {
                if i > 0 {
                    line(ui);
                }
                row(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.add_space(5.0);
                        ui.label(p.name);
                        quiet(ui, p.why);
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if p.access == Access::Granted {
                            ui.label(RichText::new("Allowed").size(12.5).color(c.quiet));
                            dot(ui, c.good);
                        } else if accent_button(ui, if p.access == Access::NotAsked { "Allow" } else { "Open settings" }, true).clicked() {
                            platform::ask_permission(p.need);
                        }
                    });
                });
            }
        });
    }

    // ---- The settings ----

    fn rewriting(&mut self, ui: &mut Ui) {
        self.key.hear();
        let c = colors(ui);
        section(ui, "Rewriting");
        card(ui, |ui| {
            option_row(ui, &mut self.s.cloud, "Ask Claude to rewrite", "End what you dictate with \"Hovirka, make it friendlier\". The text of that dictation is then sent to Anthropic, with your API key and at your cost. Everything else stays on this computer.");
            line(ui);
            row(ui, |ui| {
                ui.label("API key");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let key = &mut self.key;
                    let free = key.waiting.is_none();
                    if key.saved == Some(true) {
                        if ui.add_enabled(free, egui::Button::new("Remove")).clicked() {
                            key.ask_store(Some(None));
                        }
                        ui.label(RichText::new("Saved").size(12.5).color(c.quiet));
                        dot(ui, c.good);
                    } else {
                        let typed = key.typed.trim().to_string();
                        let save = accent_button(ui, "Save", free && !typed.is_empty()).clicked();
                        let edit = egui::TextEdit::singleline(&mut key.typed).password(true).desired_width(260.0).hint_text("sk-ant-…");
                        let entered = ui.add(edit).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        if (save || entered) && free && !typed.is_empty() {
                            key.ask_store(Some(Some(typed)));
                        }
                    }
                });
            });
            if let Some(p) = &self.key.problem {
                ui.add(egui::Label::new(RichText::new(p).size(12.5).color(c.bad)).wrap());
                ui.add_space(10.0);
            }
        });
        caption(ui, "Get a key at platform.claude.com. You can ask in English, Ukrainian, Russian, Polish, German, Spanish or French, as \"Говірка, коротше\".");
    }

    fn settings(&mut self, ui: &mut Ui) {
        section(ui, "Languages");
        self.languages(ui);
        caption(ui, "Hold the key, speak, release. The words are typed at the cursor.");

        section(ui, "Dictation");
        card(ui, |ui| {
            option_row(ui, &mut self.s.hands_free, "Hands-free", "Tap a language's key twice quickly, then speak without holding it. Press it once more to finish.");
            line(ui);
            option_row(ui, &mut self.s.commands, "Spoken commands", "Say \"new line\" or \"new paragraph\" with a short pause around it, or only \"undo that\". Ukrainian, English, Russian, Polish, German, Spanish and French.");
            line(ui);
            option_row(ui, &mut self.s.fillers, "Leave out \"um\"", "Sounds of hesitation aren't typed: \"Um, yes\" becomes \"Yes\".");
            line(ui);
            self.undo_box(ui);
        });

        section(ui, "Your words");
        if list_box(ui, WORDS, &mut self.words, "GitHub\nгітхаб = GitHub") {
            self.s.words = words::lines(&self.words);
        }
        caption(ui, "Names and terms to listen for, one per line. Or how it sounds = how to write it.");

        section(ui, "Snippets");
        if list_box(ui, "snippets", &mut self.snippets, SNIPPETS_EXAMPLE) {
            self.s.snippets = words::lines(&self.snippets);
        }
        caption(ui, &format!("Say the phrase, and the longer text is typed. \\n starts a new line:\n{SNIPPETS_EXAMPLE}"));

        section(ui, "App rules");
        if list_box(ui, "rules", &mut self.rules, RULES_EXAMPLE) {
            self.s.rules = words::lines(&self.rules);
        }
        caption(ui, &format!("How to type in one program, by its name: {RULES_EXAMPLE}. The rules are no-period (no full stop at the end), lowercase (no capital at the start) and no-breaks (spaces instead of line breaks)."));

        self.rewriting(ui);

        section(ui, "Options");
        card(ui, |ui| {
            self.microphone(ui);
            line(ui);
            switch_row(ui, &mut self.s.live, "Show live words while speaking");
            line(ui);
            let mut on = self.autostart;
            if switch_row(ui, &mut on, "Start when you sign in") {
                match platform::set_autostart(on) {
                    Ok(()) => self.autostart = on,
                    Err(e) => self.problem = Some(format!("Can't change the startup setting: {e}")),
                }
            }
        });

        if !self.permissions.is_empty() {
            section(ui, "Permissions");
            self.permission_rows(ui);
        }

        let used: Vec<&Model> = self.wanted().into_iter().flatten().collect();
        let unused = models::unused(&used);
        if !unused.is_empty() {
            section(ui, "Storage");
            card(ui, |ui| {
                row(ui, |ui| {
                    ui.label("Languages you no longer use");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(format!("Delete {} download{}", unused.len(), if unused.len() == 1 { "" } else { "s" })).clicked() {
                            for m in unused {
                                if let Err(e) = models::delete(m) {
                                    self.problem = Some(format!("Can't delete a model: {e}"));
                                }
                            }
                        }
                    });
                });
            });
        }
        if let Some(p) = &self.problem {
            ui.colored_label(colors(ui).bad, p);
        }
        ui.add_space(10.0);
        ui.vertical_centered(|ui| quiet(ui, "Changes are saved right away. Your voice never leaves this computer."));
        ui.vertical_centered(|ui| quiet(ui, concat!("Hovirka ", env!("CARGO_PKG_VERSION"))));
    }

    // ---- The setup ----

    fn setup(&mut self, ui: &mut Ui) {
        let steps: Vec<&str> = if self.permissions.is_empty() { vec!["Languages", "Try it"] } else { vec!["Permissions", "Languages", "Try it"] };
        // Without permissions to ask for, step 0 doesn't exist.
        let first = if self.permissions.is_empty() { 1 } else { 0 };
        self.step = self.step.max(first);
        let shown = self.step - first;
        let (title, subtitle) = match self.step {
            0 => ("Two permissions, then you’re ready", "Your system asks you to allow these once. Your voice never leaves this computer."),
            1 => ("Choose your languages", "Each language has its own key. Hold it, speak, release."),
            _ => ("Try it", "The words appear at the cursor, in any app."),
        };
        let c = colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(8.0);
            mark(ui, 60.0);
            ui.add_space(10.0);
            ui.label(RichText::new(title).font(FontId::new(22.0, bold())));
            quiet(ui, subtitle);
            ui.add_space(6.0);
            // The steps, as pills.
            let widths: Vec<f32> = steps.iter().map(|s| 34.0 + s.len() as f32 * 7.2).collect();
            let total = widths.iter().sum::<f32>() + 8.0 * (steps.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - total) / 2.0);
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, s) in steps.iter().enumerate() {
                    let on = i == shown;
                    let (r, _) = ui.allocate_exact_size(vec2(widths[i], 24.0), Sense::hover());
                    ui.painter().rect_filled(r, 12.0, if on { ACCENT } else { c.line });
                    let font = if on { FontId::new(12.0, bold()) } else { FontId::proportional(12.0) };
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, format!("{} · {s}", i + 1), font, if on { Color32::WHITE } else { c.text });
                }
            });
        });
        ui.add_space(12.0);
        let can_go_on = match self.step {
            0 => {
                self.permission_rows(ui);
                self.permissions.iter().all(|p| p.access == Access::Granted)
            }
            1 => {
                self.languages(ui);
                self.all_ready()
            }
            _ => {
                let first = self.s.binds.first().map(|b| (HOTKEYS[b.key].name, langs::name(&b.lang).unwrap_or("?")));
                if let Some((key, lang)) = first {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.label("Click in the box, then hold");
                        ui.label(RichText::new(key).family(bold()));
                        ui.label(format!("and say something in {lang}."));
                    });
                }
                ui.add_space(4.0);
                ui.add(egui::TextEdit::multiline(&mut self.try_text).desired_rows(4).desired_width(f32::INFINITY).hint_text("Your words appear here"));
                ui.add_space(4.0);
                if self.try_text.trim().is_empty() {
                    quiet(ui, "You can change keys and languages later in the settings.");
                } else {
                    ui.label(RichText::new("It works. Hovirka stays in the tray.").color(c.good));
                }
                true
            }
        };
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            if self.step > first && ui.button("Back").clicked() {
                self.step -= 1;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if self.step < 2 {
                    if accent_button(ui, "Continue", can_go_on).clicked() {
                        self.step += 1;
                    }
                } else if accent_button(ui, "Done", true).clicked() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }

    // ---- The panel ----

    fn panel(&mut self, ui: &mut Ui) {
        let c = colors(ui);
        let ready = self.all_ready() && self.permissions.iter().all(|p| p.access == Access::Granted);
        ui.horizontal(|ui| {
            mark(ui, 32.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Hovirka").family(bold()));
                let (text, color) = if !ready {
                    ("Finish setting up to start", c.quiet)
                } else if self.paused {
                    ("Paused", c.quiet)
                } else {
                    ("Ready · hold a key to dictate", c.good)
                };
                ui.label(RichText::new(text).size(12.0).color(color));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = !self.paused;
                if switch(ui, &mut on, "Dictation") {
                    self.paused = !on;
                    platform::tell_running(if on { platform::Tell::Resume } else { platform::Tell::Pause });
                }
            });
        });
        ui.add_space(4.0);
        if !ready && accent_button(ui, "Finish setting up…", true).clicked() {
            platform::tell_running(platform::Tell::Setup);
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let wanted = self.wanted();
        if !wanted.is_empty() {
            card(ui, |ui| {
                for (i, m) in wanted.into_iter().enumerate() {
                    if i > 0 {
                        line(ui);
                    }
                    row(ui, |ui| {
                        keycap(ui, HOTKEYS[self.s.binds[i].key].name);
                        ui.label(langs::name(&self.s.binds[i].lang).unwrap_or("?"));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if let Some(m) = m {
                                self.status(ui, m, false);
                            }
                        });
                    });
                }
            });
        }
        if !self.last.is_empty() {
            ui.add_space(2.0);
            Frame::new().fill(c.card).stroke(Stroke::new(1.0, c.line)).corner_radius(8).inner_margin(Margin::same(12)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LAST TEXT").size(11.0).family(bold()).color(c.quiet));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("Copy").clicked() {
                            ui.ctx().copy_text(self.corrected.clone());
                        }
                    });
                });
                let edit = egui::TextEdit::multiline(&mut self.corrected).id(egui::Id::unique(LAST)).desired_rows(1).desired_width(f32::INFINITY);
                if ScrollArea::vertical().id_salt(LAST).max_height(100.0).show(ui, |ui| ui.add(edit)).inner.changed() {
                    self.suggested = learn::suggest(&self.last, &self.corrected);
                }
                if self.suggested.is_empty() {
                    quiet(ui, "Correct a word here, and it can be remembered.");
                }
                // More would push the panel off the screen.
                for entry in self.suggested.iter().take(3).cloned().collect::<Vec<_>>() {
                    self.remember(ui, entry);
                }
            });
        }
        if let Some(p) = &self.problem {
            ui.colored_label(c.bad, p);
        }
        ui.add_space(4.0);
        line(ui);
        ui.add_space(2.0);
        for (title, tell) in [("Settings…", Some(platform::Tell::Settings)), ("Quit Hovirka", None)] {
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
            if resp.hovered() {
                ui.painter().rect_filled(r, 5.0, c.hover);
            }
            ui.painter().text(pos2(r.left() + 10.0, r.center().y), egui::Align2::LEFT_CENTER, title, FontId::proportional(14.0), c.text);
            if resp.clicked() {
                match tell {
                    Some(t) => platform::tell_running(t),
                    None => platform::quit_running(),
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// An entry learnt from the correction, and buttons to add it. Nothing is added without a click.
    fn remember(&mut self, ui: &mut Ui, entry: String) {
        ui.add(egui::Label::new(format!("Remember: {entry}")).wrap());
        let known = self.s.words.contains(&entry);
        let mut cases = learn::forms(&entry);
        cases.retain(|e| !self.s.words.contains(e));
        ui.horizontal(|ui| {
            if known {
                quiet(ui, "In your words");
            } else if ui.button("Remember").clicked() {
                self.add_words(vec![entry]);
            }
            if !cases.is_empty() && ui.button("Add other cases").on_hover_text(cases.join("\n")).clicked() {
                self.add_words(cases);
            }
        });
    }

    fn add_words(&mut self, entries: Vec<String>) {
        self.s.words.extend(entries);
        self.words = self.s.words.join("\n");
    }

    /// The panel sits above the tray, at the bottom right, and goes away when it loses focus.
    fn place_panel(&mut self, ctx: &egui::Context, height: f32) {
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

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.reread(); // before anything can change them
        let before = self.s.clone();
        self.frames += 1;
        // The user gives permissions in the system's settings, and the running app may change things.
        if self.checked.elapsed() >= CHECK_EVERY {
            self.checked = Instant::now();
            self.permissions = platform::permissions();
        }
        ui.ctx().request_repaint_after(CHECK_EVERY);
        let page = Frame::new().fill(colors(ui).page);
        let mut height = 0.0;
        egui::CentralPanel::default().frame(page).show(ui, |ui| match self.mode {
            Mode::Panel => {
                let top = ui.cursor().top();
                Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.panel(ui)
                });
                height = ui.cursor().top() - top;
            }
            mode => {
                let margin = Frame::new().inner_margin(Margin::symmetric(24, 18));
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    margin.show(ui, |ui| if mode == Mode::Setup { self.setup(ui) } else { self.settings(ui) })
                });
            }
        });
        if self.mode == Mode::Panel {
            self.place_panel(ui.ctx(), height);
        }
        if self.s != before {
            self.problem = settings::set(self.s.clone()).err().map(|e| format!("Can't save the settings: {e}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_become_settings() {
        let ctx = egui::Context::default();
        style(&ctx);
        // The panel's mode doesn't look for microphones.
        let mut w = Window::new(Mode::Panel);
        let enter = |pressed| egui::Event::Key { key: egui::Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let text = |t: &str| egui::Event::Text(t.into());
        for events in [vec![], vec![text("Hovirka")], vec![enter(true), enter(false)], vec![enter(true), enter(false)], vec![text("гітхаб = GitHub")]] {
            ctx.memory_mut(|m| m.request_focus(egui::Id::unique(WORDS)));
            _ = ctx.run_ui(egui::RawInput { events, focused: true, ..Default::default() }, |ui| w.settings(ui));
        }
        assert_eq!(w.words, "Hovirka\n\nгітхаб = GitHub"); // the empty line stays while typing
        assert_eq!(w.s.words, ["Hovirka", "гітхаб = GitHub"]);
    }

    #[test]
    fn a_word_added_elsewhere_stays() {
        let mut w = Window::new(Mode::Panel);
        w.words = "Hovirka\n".into();
        let mut s = w.s.clone();
        s.words = vec!["Hovirka".into()];
        w.take(s.clone());
        assert_eq!(w.words, "Hovirka\n"); // the line being started is kept
        s.words.push("GitHub".into());
        w.take(s);
        assert_eq!(w.words, "Hovirka\nGitHub");
    }

    #[test]
    fn a_correction_in_the_panel_suggests_words() {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(Mode::Panel);
        (w.last, w.corrected) = ("Залий на гітхаб\nсьогодні".into(), "Залий на \nсьогодні".into());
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
    fn a_key_that_was_not_saved_stays_in_the_box() {
        // As if the store had answered: the real one is never asked here.
        let answered = |saved, r: Result<(), &str>| {
            let (tx, rx) = channel();
            _ = tx.send((saved, r.map_err(String::from)));
            let mut k = ApiKey { typed: "sk-ant-x".into(), waiting: Some(rx), ..ApiKey::default() };
            k.hear();
            (k.typed, k.saved, k.problem)
        };
        assert_eq!(answered(false, Err("locked")), ("sk-ant-x".into(), Some(false), Some("locked".into())));
        assert_eq!(answered(true, Ok(())), (String::new(), Some(true), None));
    }

    #[test]
    fn the_undo_key_is_not_given_to_a_language() {
        let s = Settings { binds: vec![Bind { key: 0, lang: "en".into() }], undo_key: Some(1), ..settings::get() };
        assert_eq!(free_key(&s), Some(2));
    }
}
