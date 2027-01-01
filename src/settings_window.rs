//! The app's windows on Windows and Linux, each a process of its own: the settings (`--settings`), the first-run
//! setup (`--setup`) and the small panel by the tray icon (`--panel`). macOS has native ones instead.
//! Every change is saved at once; the running app picks it up. Models are downloaded here.

mod ai;
mod choose;
mod dictation;
mod guide;
mod help;
mod languages;
pub(crate) mod lists;
mod look_tab;
mod mic;
mod news;
mod panel;
mod preview;
pub(crate) mod search;
mod setup;
mod slang;
mod styles;
mod tabs;
mod talks;
mod widgets;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use eframe::egui::{self, Frame, Margin, ScrollArea, Ui, pos2, vec2};

use ai::{ApiKey, Listening, Trial};
use choose::{Choosing, Note};
use guide::Guide;
use languages::Download;
use mic::Mic;
use panel::PANEL_WIDTH;
use preview::Preview;
use slang::SlangPage;
use styles::Styles;
use tabs::Tab;
pub(crate) use widgets::*;

use crate::cloud::Service;
use crate::features::Feature;
use crate::langs;
use crate::look::Windows;
use crate::platform::{Access, NEWS_TITLE, Permission, SETTINGS_TITLE, TOUR_TITLE};
use crate::settings::{self, NEWS, Settings, Slot, one_line as tidy};
use crate::slang::SETS;
use crate::talk::store::Keep;
use crate::talk::wire;
use crate::tour_window::Show;
use crate::tr::{self, fill, tr};
use crate::{api_key, audio, platform, recent};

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
pub fn open(arg: &str) -> Result<(), String> {
    open_with(&[arg])
}

/// Opens the settings on this tab: see `Tab::ALL`; "words:uk-it" for a set of slang there. One that is open already is
/// only shown.
pub(crate) fn open_tab(tab: &str) -> Result<(), String> {
    open_with(&["--settings", tab])
}

/// Opens the tour on its last step, the list of everything.
pub(crate) fn open_list() -> Result<(), String> {
    open_with(&["--tour", "all"])
}

fn open_with(args: &[&str]) -> Result<(), String> {
    std::env::current_exe().and_then(|e| program(e).args(args).spawn()).map(reap).map_err(|e| fill("Can't open the window: {error}", &[("error", &e.to_string())]))
}

/// What the running app gives the panel, in its environment: the last text, whether dictation is paused, and whether the
/// app can look for updates.
pub const LAST_TEXT: &str = "HOVIRKA_LAST_TEXT"; // not translated
pub const PAUSED: &str = "HOVIRKA_PAUSED"; // not translated
pub const UPDATES: &str = "HOVIRKA_UPDATES"; // not translated

/// To start a program that isn't given what the panel was: the last text is no business of the browser's.
fn program(path: impl AsRef<std::ffi::OsStr>) -> std::process::Command {
    let mut c = std::process::Command::new(path);
    c.env_remove(LAST_TEXT).env_remove(PAUSED).env_remove(UPDATES);
    c
}

/// Waits for a started program on the side: on Linux it would otherwise stay as a zombie while this one runs.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || child.wait());
}

/// Opens a web page. Not `ctx.open_url`, which does nothing without eframe's "links" feature.
pub(crate) fn browse(url: &str) -> Result<(), String> {
    let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    program(opener).arg(url).spawn().map(reap).map_err(|e| fill("Can't open the browser: {error}", &[("error", &e.to_string())]))
}

pub fn run(mode: Mode) -> Result<(), String> {
    start(mode, "")
}

/// The settings, on the tab of this name: see `open_tab`.
pub fn run_settings(at: &str) -> Result<(), String> {
    start(Mode::Settings, at)
}

/// The tour, from its start, or on its last step for "all".
pub fn run_tour(at: &str) -> Result<(), String> {
    start(Mode::Tour, at)
}

fn start(mode: Mode, at: &str) -> Result<(), String> {
    let at = at.to_string();
    let title = match mode {
        Mode::Settings | Mode::Setup => SETTINGS_TITLE,
        Mode::Tour => TOUR_TITLE,
        Mode::News => NEWS_TITLE,
        Mode::Panel => "Hovirka", // not translated
    };
    // One of each is enough: another process may have opened it.
    #[cfg(windows)]
    if mode != Mode::Panel && platform::show_window(title) {
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(ICON).map_err(|e| e.to_string())?;
    let size = match mode {
        Mode::Settings => [SETTINGS_WIDTH, 720.0],
        Mode::Setup => [600.0, 580.0],
        Mode::Panel => [PANEL_WIDTH, 360.0],
        Mode::Tour => [600.0, 656.0],
        Mode::News => [560.0, NEWS_HEIGHT],
    };
    let mut viewport = egui::ViewportBuilder::default().with_inner_size(size).with_resizable(false).with_maximize_button(false).with_icon(icon).with_app_id("hovirka");
    if mode == Mode::Panel {
        // Like the system's own flyouts: no frame, above the others, gone when you click elsewhere.
        viewport = viewport.with_decorations(false).with_always_on_top().with_taskbar(false);
    }
    if mode == Mode::Settings {
        // Only the height can be changed.
        viewport = viewport.with_resizable(true).with_min_inner_size([SETTINGS_WIDTH, SETTINGS_LOW]).with_max_inner_size([SETTINGS_WIDTH, 10_000.0]);
    }
    viewport = viewport.with_title(tr(title));
    let options = eframe::NativeOptions { viewport, centered: mode != Mode::Panel, ..Default::default() };
    eframe::run_native(SETTINGS_TITLE, options, Box::new(move |cc| {
        style(&cc.egui_ctx);
        let mut window = Window::new(mode);
        window.real = true;
        window.go_to(&at);
        apply_look(&cc.egui_ctx, &window.s.look);
        Ok(Box::new(window))
    }))
    .map_err(|e| e.to_string())
}

const ICON: &[u8] = include_bytes!("../res/icon.png");
const CHECK_EVERY: Duration = Duration::from_secs(1);
/// The settings, with their menu, and the least height they can be given.
const SETTINGS_WIDTH: f32 = 860.0;
const SETTINGS_LOW: f32 = 560.0;
/// The news with all their rows, where the screen is high enough.
const NEWS_HEIGHT: f32 = 795.0;

pub(crate) struct Window {
    pub(crate) mode: Mode,
    /// In the order of `Service::ALL`, so that one's key never reaches another.
    keys: [ApiKey; 3],
    /// The server's address and model and the app's name as typed, until the user is done.
    address: String,
    model: String,
    pub(crate) name: String,
    trial: Option<Trial>,
    listening: Option<Listening>,
    /// The language whose name couldn't be heard, and why.
    unheard: Option<(String, String)>,
    pub(crate) s: Settings,
    mics: Vec<(String, String)>,
    /// The check of the microphone.
    mic: Mic,
    langs: Vec<(&'static str, &'static str)>,
    search: String,
    /// What is typed in the settings' own search.
    query: String,
    /// The row found by it, to be shown.
    found: Option<tabs::Found>,
    /// A snippet's phrase and text, and a program's name, as typed, until they're added.
    new_snippet: (String, String),
    new_app: String,
    /// When the settings file that `s` comes from was written.
    saved: Option<SystemTime>,
    autostart: bool,
    downloads: HashMap<&'static str, Arc<Download>>,
    pub(crate) problem: Option<String>,
    permissions: Vec<Permission>,
    checked: Instant,
    /// The setup's step: the permissions (if the system has any), the languages, a try.
    step: usize,
    try_text: String,
    /// The last texts, the newest first, from the running app; `last` is the newest.
    recent: Vec<String>,
    /// The panel: the last text, whether dictation is paused and whether there can be updates, from the running app.
    last: String,
    paused: bool,
    updates: bool,
    /// The panel: the last text as the user corrects it, and the entries that suggests.
    corrected: String,
    suggested: Vec<String>,
    /// The panel's height on screen.
    height: f32,
    frames: u32,
    was_focused: bool,
    /// The tour's and the news' own; taken out while it draws.
    pub(crate) show: Option<Show>,
    /// Whether this is a window on screen, which may act on the system: start programs, listen to the keyboard, change
    /// what starts with it or what is stored. Not one that a test draws.
    real: bool,
    /// The settings' tab, kept while the window is open.
    tab: Tab,
    /// The theme and the light or dark that the window is colored in.
    colored: Option<(usize, Windows)>,
    choosing: Option<Choosing>,
    /// What there is to say about one of the keys.
    note: Option<(Slot, Note)>,
    styles: Styles,
    slang: SlangPage,
    preview: Preview,
    guide: Guide,
    /// The panel's tip, chosen as it opens: after one is closed, the next waits until it's opened again.
    tip: Option<Option<(Feature, &'static str)>>,
    /// The language the window's title is in.
    titled: tr::Ui,
    /// Where the conversations are, and what the app and its windows tell each other of them.
    pub(crate) talks: std::path::PathBuf,
    /// The panel: what the app last told of a conversation, and when that was read.
    talk: wire::Now,
    talk_read: Option<Instant>,
    /// The settings: how many conversations the chosen time to keep them would delete, and when they were counted.
    doomed: Option<(Keep, Instant, usize)>,
}

impl Window {
    pub(crate) fn new(mode: Mode) -> Window {
        let permissions = platform::permissions();
        let step = if permissions.iter().all(|p| p.access == Access::Granted) { 1 } else { 0 };
        let recent = recent::unpack(&std::env::var(LAST_TEXT).unwrap_or_default());
        let last = recent.first().cloned().unwrap_or_default();
        let s = settings::get();
        let styles = Styles::of(&s.styles);
        Window {
            mode,
            keys: Default::default(),
            address: s.server.clone(),
            model: s.model.clone(),
            name: s.name.clone(),
            trial: None,
            listening: None,
            unheard: None,
            new_snippet: Default::default(),
            new_app: String::new(),
            s,
            saved: None,
            mics: if matches!(mode, Mode::Settings | Mode::Setup | Mode::Panel) { audio::microphones() } else { Vec::new() },
            mic: Mic::default(),
            langs: langs::all(),
            search: String::new(),
            query: String::new(),
            found: None,
            autostart: platform::autostart(),
            downloads: HashMap::new(),
            problem: None,
            permissions,
            checked: Instant::now(),
            step,
            try_text: String::new(),
            corrected: last.clone(),
            last,
            recent,
            suggested: Vec::new(),
            height: 0.0,
            paused: std::env::var_os(PAUSED).is_some(),
            updates: std::env::var_os(UPDATES).is_some(),
            frames: 0,
            was_focused: false,
            show: matches!(mode, Mode::Tour | Mode::News).then(Show::new),
            real: false,
            tab: Tab::default(),
            colored: None,
            choosing: None,
            note: None,
            styles,
            slang: SlangPage::default(),
            preview: Preview::default(),
            guide: Guide::default(),
            tip: None,
            titled: tr::now(),
            talks: crate::controller::talks_folder(),
            talk: Default::default(),
            talk_read: None,
            doomed: None,
        }
    }

    /// Where the command line asked to start: a tab, and on it a set of slang; or the end of the tour.
    pub(crate) fn go_to(&mut self, at: &str) {
        let (tab, set) = at.split_once(':').unwrap_or((at, ""));
        self.slang.open = SETS.iter().find(|s| s.id == set);
        // Or a row of the section, by its anchor for the search.
        self.found = tabs::Found::named(set);
        // A set was once on the page of the words, and is still asked for there.
        self.tab = if self.slang.open.is_some() && tab == "words" { Tab::Slang } else { Tab::named(tab) };
        if let Some(show) = self.show.as_mut().filter(|_| self.mode == Mode::Tour && at == "all") {
            show.show_list();
        }
    }

    /// Whether this is a window on screen: see `real`.
    pub(crate) fn real(&self) -> bool {
        self.real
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

    pub(crate) fn take(&mut self, s: Settings) {
        // A box keeps what is typed, unless the setting really changed.
        for (text, was, new) in [(&mut self.address, &self.s.server, &s.server), (&mut self.model, &self.s.model, &s.model)] {
            if was != new {
                text.clone_from(new);
            }
        }
        if self.s.name != s.name {
            self.name.clone_from(&s.name);
            self.listening = None;
            self.unheard = None;
        }
        // What is being typed in a style's boxes stays, unless the styles really changed.
        if self.styles.entries() != s.styles {
            self.styles = Styles::of(&s.styles);
        }
        // A note about a key is about the keys as they were.
        if self.s.binds != s.binds || self.s.undo_key != s.undo_key {
            (self.choosing, self.note) = (None, None);
        }
        self.s = s;
    }

    /// Takes the name the user is done typing.
    pub(crate) fn rename(&mut self) {
        if self.s.rename(&self.name) {
            self.listening = None;
            self.unheard = None;
        }
        self.name.clone_from(&self.s.name);
    }

    /// The window is closing, maybe with a box still being typed in.
    fn keep_typed(&mut self) {
        self.s.server = tidy(&self.address);
        self.s.model = tidy(&self.model);
        self.rename();
        let key = self.keys[Service::Server as usize].typed.trim();
        // Not on a thread, which would end with the window.
        if !key.is_empty() {
            _ = api_key::save(&self.server(), Some(key));
        }
    }

}

impl Window {
    /// Everything in the window, for one frame.
    pub(crate) fn draw(&mut self, ui: &mut Ui) {
        // Both before anything is drawn.
        self.follow_keys(ui.ctx());
        self.follow_mic();
        let look = (self.s.look.theme, self.s.look.windows);
        if self.colored != Some(look) {
            apply_look(ui.ctx(), &self.s.look);
            self.colored = Some(look);
            ui.ctx().request_repaint();
        }
        match self.mode {
            Mode::Panel => {
                Frame::new().inner_margin(Margin::same(14)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.panel(ui)
                });
            }
            Mode::Tour | Mode::News => {
                if let Some(mut show) = self.show.take() {
                    show.draw(self, ui);
                    self.show = Some(show);
                }
            }
            Mode::Setup => {
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    Frame::new().inner_margin(Margin::symmetric(24, 18)).show(ui, |ui| self.setup(ui))
                });
            }
            Mode::Settings => self.settings(ui),
        }
    }

    /// The settings, the tour and the news are taller than a low screen, where they become as high as it allows and scroll.
    fn fit(&self, ctx: &egui::Context) {
        let (monitor, inner) = ctx.input(|i| (i.viewport().monitor_size, i.viewport().inner_rect));
        let (Some(m), Some(inner)) = (monitor, inner) else { return };
        // The title bar and the taskbar.
        let mut room = m.y - 88.0;
        if self.mode == Mode::Settings {
            room = room.max(SETTINGS_LOW);
        }
        // Not just once: the window is put back to its first size as it first shows.
        if self.frames >= 2 && inner.height() > room + 1.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(vec2(inner.width(), room)));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos2((m.x - inner.width()) / 2.0, 0.0)));
        }
    }
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.reread(); // before anything can change them
        let before = self.s.clone();
        // Seen once shown, however it was opened.
        if self.mode == Mode::News && self.s.has_news(NEWS) {
            self.s.seen = NEWS.into();
        }
        self.frames += 1;
        // The user gives permissions in the system's settings, and the running app may change things.
        if self.checked.elapsed() >= CHECK_EVERY {
            self.checked = Instant::now();
            self.permissions = platform::permissions();
        }
        ui.ctx().request_repaint_after(CHECK_EVERY);
        let page = Frame::new().fill(colors(ui).page);
        let mut height = 0.0;
        egui::CentralPanel::default().frame(page).show(ui, |ui| {
            let top = ui.cursor().top();
            self.draw(ui);
            height = ui.cursor().top() - top;
        });
        if self.mode == Mode::Panel {
            self.place_panel(ui.ctx(), height);
        }
        if matches!(self.mode, Mode::Settings | Mode::Tour | Mode::News) {
            self.fit(ui.ctx());
        }
        if ui.input(|i| i.viewport().close_requested()) {
            self.stop_choosing(); // gives the keys back
            self.mic = Mic::default(); // closes the microphone
            match self.mode {
                Mode::Settings => self.keep_typed(),
                Mode::Tour => self.rename(), // a name may still be in its box
                _ => {}
            }
        }
        if self.s != before {
            self.problem = settings::set(self.s.clone()).err().map(|e| fill("Can't save the settings: {error}", &[("error", &e)]));
        }
        // The language may be changed here, and the title with it.
        if self.titled != tr::now() {
            self.titled = tr::now();
            let title = match self.mode {
                Mode::Settings | Mode::Setup => Some(SETTINGS_TITLE),
                Mode::Tour => Some(TOUR_TITLE),
                Mode::News => Some(NEWS_TITLE),
                Mode::Panel => None,
            };
            if let Some(title) = title {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(tr(title).into()));
            }
        }
    }
}

#[cfg(test)]
mod tests;
