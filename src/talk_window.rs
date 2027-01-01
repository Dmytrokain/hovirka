//! The window with the conversations on Windows and Linux, a process of its own (`--talks`). The running app records:
//! this window asks it to, and shows what it writes. macOS has a native one.

mod hear;
mod icons;
mod live;
pub(crate) mod parts;
mod save;
mod saved;
mod side;
mod start;
mod summary;
mod tidy;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Align, Frame, Key, Layout, Margin, RichText, Stroke, Ui, UiBuilder, vec2};

use self::hear::Hear;
use self::saved::Edit;
use self::side::Entries;
use self::start::Start;
use self::summary::Summaries;
use self::tidy::Tidying;
use crate::platform::TALKS_TITLE;
use crate::settings::{self, Settings};
use crate::settings_window::{apply_look, bold, colors, style};
use crate::talk::store::{Change, Stamp, Store, Talk, stamp};
use crate::talk::wire::{self, Now, Order};
use crate::tr::{self, fill, tr};

/// How often the window looks at what the app does, while it records or is asked to.
const BUSY: Duration = Duration::from_millis(200);
const CALM: Duration = Duration::from_secs(1);
const SIZE: [f32; 2] = [900.0, 620.0];
const LEAST: [f32; 2] = [760.0, 480.0];
const SIDE: f32 = 236.0;

#[derive(Clone, PartialEq)]
enum View {
    New,
    Talk(String),
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Text,
    Summary,
}

/// The conversation on screen. It's read again only when its file changes, as an hour of talk has a thousand lines.
struct Open {
    talk: Rc<Talk>,
    stamp: Stamp,
}

pub(crate) struct TalkWindow {
    /// Whether this is a window on screen, which may open the microphone for its meter, start programs, call a service
    /// and save the settings. Not one that a test draws.
    real: bool,
    store: Store,
    s: Settings,
    /// When the settings file that `s` comes from was written, and when that was last looked at.
    settings_at: Option<SystemTime>,
    looked: Instant,
    /// What the app is doing.
    now: Now,
    view: View,
    tab: Tab,
    /// The words as they were said are on screen, though there are tidied ones.
    original: bool,
    open: Option<Open>,
    entries: Entries,
    edit: Option<Edit>,
    /// Asked whether the conversation on screen is to be deleted.
    deleting: bool,
    /// Asked whether AI's text on screen is to be made again, which loses what the user changed in it.
    redoing: bool,
    /// When the text was copied, which its button says for a while.
    copied: Option<Instant>,
    /// The app was asked to record, and hasn't begun.
    start: Option<Start>,
    /// The app was asked to finish, and still writes the last words.
    finishing: bool,
    /// The time whose words are to be scrolled to, and the one that was, which stays marked.
    jump: Option<f32>,
    marked: Option<f32>,
    /// The microphone and the computer's sound, open for their bars, and those that are still closing.
    hear: Option<Hear>,
    closing: Vec<Hear>,
    summaries: Summaries,
    tidying: Tidying,
    saving: save::Saving,
    problem: Option<String>,
    /// The theme and the language the window is in.
    colored: Option<(usize, crate::look::Windows)>,
    titled: tr::Ui,
}

impl TalkWindow {
    /// `folder`: where the conversations are.
    pub(crate) fn new(folder: PathBuf, s: Settings) -> TalkWindow {
        TalkWindow {
            real: false,
            store: Store { folder },
            s,
            settings_at: None,
            looked: Instant::now(),
            now: Now::default(),
            view: View::New,
            tab: Tab::Text,
            original: false,
            open: None,
            entries: Entries::default(),
            edit: None,
            deleting: false,
            redoing: false,
            copied: None,
            start: None,
            finishing: false,
            jump: None,
            marked: None,
            hear: None,
            closing: Vec::new(),
            summaries: Summaries::default(),
            tidying: Tidying::default(),
            saving: save::Saving::default(),
            problem: None,
            colored: None,
            titled: tr::now(),
        }
    }

    /// Shows another thing. What was typed is kept.
    fn go(&mut self, view: View) {
        self.commit();
        if self.view != view {
            (self.view, self.tab, self.open) = (view, Tab::Text, None);
            (self.jump, self.marked, self.problem) = (None, None, None);
            (self.original, self.copied) = (false, None);
        }
        (self.deleting, self.redoing) = (false, false);
    }

    /// Whether the conversation being recorded is this one.
    fn recording(&self, id: &str) -> bool {
        self.now.recording && self.now.id == id
    }

    /// Asks the running app.
    fn ask(&mut self, order: Order) -> bool {
        let asked = wire::ask(&self.store.folder, &order);
        self.problem = asked.as_ref().err().cloned();
        asked.is_ok()
    }

    fn add(&mut self, id: &str, change: &Change) {
        self.problem = self.store.add(id, change).err();
    }

    /// Takes in what has happened since the last frame.
    fn follow(&mut self, ctx: &egui::Context) {
        self.reread();
        let now = wire::now(&self.store.folder);
        // A recording begins, or is going on as the window opens: it's what to show.
        if now.recording && (!self.now.recording || now.id != self.now.id) {
            self.go(View::Talk(now.id.clone()));
            (self.start, self.finishing) = (None, false);
            // In the list at once.
            self.entries.forget();
        }
        self.finishing &= now.recording;
        self.now = now;
        self.send_start();
        if let View::Talk(id) = &self.view {
            let stamp = stamp(&self.store.folder.join(format!("{id}.talk")));
            if self.open.as_ref().map(|o| o.stamp) != stamp {
                let talk = self.store.read(id).map(Rc::new);
                self.open = talk.zip(stamp).map(|(talk, stamp)| Open { talk, stamp });
            }
            // Deleted elsewhere, or no longer kept.
            if self.open.is_none() {
                self.go(View::New);
                self.entries.forget();
            }
        }
        self.entries.follow(&self.store);
        self.take_summaries();
        self.take_tidied();
        let busy = self.now.recording || self.start.is_some();
        ctx.request_repaint_after(if busy { BUSY } else { CALM });
    }

    /// Takes in what was saved elsewhere meanwhile: the panel and the settings change things too.
    fn reread(&mut self) {
        if !self.real || self.looked.elapsed() < CALM && self.settings_at.is_some() {
            return;
        }
        self.looked = Instant::now();
        let at = std::fs::metadata(settings::path()).and_then(|m| m.modified()).ok();
        if at.is_none() || at == self.settings_at {
            return;
        }
        let was = settings::get();
        if !settings::load() {
            return settings::use_for_now(was); // it couldn't be read just now
        }
        self.settings_at = at;
        self.s = settings::get();
    }

    /// Everything in the window, for one frame.
    pub(crate) fn draw(&mut self, ui: &mut Ui) {
        self.follow(ui.ctx());
        let look = (self.s.look.theme, self.s.look.windows);
        if self.colored != Some(look) {
            apply_look(ui.ctx(), &self.s.look);
            self.colored = Some(look);
            ui.ctx().request_repaint();
        }
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            (self.deleting, self.redoing) = (false, false);
        }
        let all = ui.available_rect_before_wrap();
        let split = all.left() + SIDE;
        let part = |ui: &mut Ui, rect: egui::Rect| ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
        let mut side = part(ui, all.with_max_x(split).shrink2(vec2(12.0, 14.0)));
        self.side(&mut side);
        ui.painter().vline(split, all.y_range(), Stroke::new(1.0, colors(ui).line));
        let mut main = part(ui, all.with_min_x(split).shrink2(vec2(24.0, 18.0)));
        main.spacing_mut().item_spacing.y = 12.0;
        let mut seen = false;
        match self.view.clone() {
            View::New => {
                seen = true;
                self.new_talk(&mut main);
            }
            View::Talk(id) => {
                if let Some(talk) = self.open.as_ref().map(|o| o.talk.clone()) {
                    if self.recording(&id) { self.live(&mut main, &talk) } else { self.saved(&mut main, &talk) }
                }
            }
        }
        ui.advance_cursor_after_rect(all);
        self.meters(ui.ctx(), seen);
    }

    /// The window is closing: what is typed is kept, and the microphone closed.
    fn close(&mut self) {
        self.commit();
        self.close_meters();
    }
}

/// The name of what is on screen.
fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(18.0).family(bold()));
}

/// A note at the very bottom, and what `above` draws over it.
fn footed(ui: &mut Ui, note: &str, above: impl FnOnce(&mut Ui)) {
    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
        crate::settings_window::quiet(ui, note);
        ui.with_layout(Layout::top_down(Align::Min), above);
    });
}

/// A problem in the color for one, if there is any.
fn trouble(ui: &mut Ui, text: &str) {
    if !text.is_empty() {
        let c = colors(ui).bad;
        ui.label(RichText::new(text).color(c));
    }
}

impl eframe::App for TalkWindow {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let page = Frame::new().fill(colors(ui).page).inner_margin(Margin::ZERO);
        egui::CentralPanel::default().frame(page).show(ui, |ui| self.draw(ui));
        if ui.input(|i| i.viewport().close_requested()) {
            self.close();
        }
        // The language may be changed in the settings, and the title with it.
        if self.titled != tr::now() {
            self.titled = tr::now();
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(tr(TALKS_TITLE).into()));
        }
    }
}

const ICON: &[u8] = include_bytes!("../res/icon.png");

pub fn run() -> Result<(), String> {
    // One of it is enough: another process may have opened it.
    #[cfg(windows)]
    if crate::platform::show_window(TALKS_TITLE) {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
    let viewport = egui::ViewportBuilder::default().with_inner_size(SIZE).with_min_inner_size(LEAST).with_icon(icon).with_app_id("hovirka").with_title(tr(TALKS_TITLE));
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native(TALKS_TITLE, options, Box::new(|cc| {
        style(&cc.egui_ctx);
        let mut window = TalkWindow::new(crate::controller::talks_folder(), settings::get());
        window.real = true;
        Ok(Box::new(window))
    }))
    .map_err(|e| fill("Can't open the window: {error}", &[("error", &e.to_string())]))
}
