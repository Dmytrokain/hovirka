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
use crate::{api_key, audio, platform, recent, words};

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
        Mode::Tour => [600.0, 590.0],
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

/// The last texts as the running app gives them; until it packs them, one plain text.
fn last_texts(given: &str) -> Vec<String> {
    let texts = recent::unpack(given);
    if texts.is_empty() && !given.is_empty() && given != "[]" { vec![given.into()] } else { texts }
}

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
    /// The user's own words as typed, one in each line.
    words: String,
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
        let recent = last_texts(&std::env::var(LAST_TEXT).unwrap_or_default());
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
            words: s.words.join("\n"),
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
            show: matches!(mode, Mode::Tour | Mode::News).then(|| Show::new(mode)),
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
        // A box keeps what is typed, with its empty lines, unless the list really changed.
        if words::lines(&self.words) != s.words {
            self.words = s.words.join("\n");
        }
        // The same for a line being typed.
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
mod tests {
    use super::*;
    use crate::cloud::Service;
    use crate::keys::{ALT, Bind, Hotkey, KEYS};
    use crate::look::{Look, THEMES};

    /// A window on these settings that only draws: it can be clicked anywhere, and nothing on the system changes.
    fn window(mode: Mode, tab: Tab, s: Settings) -> (Window, egui::Context) {
        let ctx = egui::Context::default();
        style(&ctx);
        let mut w = Window::new(mode);
        w.take(s);
        w.tab = tab;
        (w, ctx)
    }

    /// The window's size; the settings as high as on a low screen.
    const SIZE: egui::Vec2 = vec2(SETTINGS_WIDTH, 680.0);
    /// Where the menu ends.
    const MENU: u32 = 212;

    /// Draws one frame. Returns how far right anything reached, within what scrolls too.
    fn draw(w: &mut Window, ctx: &egui::Context, events: Vec<egui::Event>) -> f32 {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)), events, focused: true, ..Default::default() };
        // What is too wide makes its parts wider than the window.
        let mut right = 0.0;
        _ = ctx.run_ui(input, |ui| {
            w.draw(ui);
            right = ui.min_rect().right();
        });
        right
    }

    fn click(at: egui::Pos2) -> Vec<egui::Event> {
        let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        vec![egui::Event::PointerMoved(at), button(true), button(false)]
    }

    /// The longest of everything that can be on a tab.
    fn long(look: Look) -> Settings {
        let mut langs = langs::all();
        langs.sort_by_key(|l| std::cmp::Reverse(l.1.len()));
        let key = |code: &str| Hotkey { with: 15, code: Hotkey::named(code).unwrap().code };
        let endless = "Найдовше-імʼя-яке-можна-придумати".repeat(4);
        Settings {
            binds: vec![Bind { key: key("Numpad 0"), lang: langs[0].0.into() }, Bind { key: key("Numpad 1"), lang: langs[1].0.into() }],
            undo_key: Some(key("Numpad 2")),
            words: vec![endless.clone()],
            snippets: vec![format!("{endless} = {endless}")],
            rules: vec![endless.clone()],
            styles: vec![format!("{endless} = {}", "дуже довго ".repeat(90)), "as a list = One point per line.".into()],
            server: endless.clone(),
            model: endless.clone(),
            name: endless,
            cloud: true,
            service: Service::Server,
            look,
            ..settings::get()
        }
    }

    #[test]
    fn every_tab_fits_in_every_look() {
        for (theme, windows) in (0..THEMES.len()).flat_map(|t| [(t, Windows::Light), (t, Windows::Dark)]) {
            for (tab, title, _) in Tab::ALL {
                let (mut w, ctx) = window(Mode::Settings, tab, long(Look { theme, windows, ..Look::FIRST }));
                w.keys[Service::Server as usize].saved = Some(true);
                // Every kind of thing said about a key.
                w.note = Some((Slot::Lang(0), Note::Taken(w.s.binds[1].key, Slot::Undo)));
                for _ in 0..3 {
                    let right = draw(&mut w, &ctx, vec![]);
                    assert!(right <= SIZE.x + 0.5, "{title} {theme} {windows:?}: {right}");
                }
            }
        }
        for mode in [Mode::Setup, Mode::Panel] {
            let (mut w, ctx) = window(mode, Tab::default(), long(Look::FIRST));
            w.step = 1;
            draw(&mut w, &ctx, vec![]);
            assert!(mode == Mode::Panel || draw(&mut w, &ctx, vec![]) <= SIZE.x + 0.5);
        }
    }

    /// Clicks all over each tab, and looks at what has changed.
    #[test]
    fn a_tab_changes_only_its_own_settings() {
        let s = Settings { binds: vec![Bind { key: Hotkey::first(3).unwrap(), lang: "en".into() }], styles: vec!["as a list = One point per line.".into()], cloud: false, ..settings::get() };
        for (tab, title, _) in Tab::ALL {
            let (mut w, ctx) = window(Mode::Settings, tab, s.clone());
            let mut changed = false;
            for y in (0..SIZE.y as u32).step_by(13) {
                // The menu is left alone.
                for x in (MENU + 20..SIZE.x as u32 - 10).step_by(21) {
                    // A tile of the Help tab goes to another.
                    w.tab = tab;
                    draw(&mut w, &ctx, click(egui::pos2(x as f32, y as f32)));
                    changed |= w.s != s;
                }
            }
            let now = w.s.clone();
            let mut may = s.clone();
            match tab {
                Tab::Languages => (may.binds, may.undo_key) = (now.binds.clone(), now.undo_key),
                Tab::Dictation => {
                    (may.hands_free, may.commands, may.fillers, may.mic, may.live) = (now.hands_free, now.commands, now.fillers, now.mic.clone(), now.live);
                    (may.greet, may.moving, may.sounds, may.milestones) = (now.greet, now.moving, now.sounds, now.milestones);
                }
                Tab::Words => may.words = now.words.clone(),
                Tab::Slang => may.slang = now.slang.clone(),
                Tab::Snippets => may.snippets = now.snippets.clone(),
                Tab::Apps => may.rules = now.rules.clone(),
                Tab::Ai => (may.cloud, may.service, may.server, may.model, may.name, may.heard, may.styles) = (now.cloud, now.service, now.server.clone(), now.model.clone(), now.name.clone(), now.heard.clone(), now.styles.clone()),
                Tab::Look => (may.look, may.ui) = (now.look.clone(), now.ui), // and the language of the windows
                Tab::Help => {}
                Tab::Talks => (may.talk_lang, may.talk_remind, may.talk_echo, may.talk_keep) = (now.talk_lang.clone(), now.talk_remind, now.talk_echo, now.talk_keep),
            }
            assert_eq!(now, may, "{title}");
            // And the clicks did reach something.
            // Without something in it, a list of words has nothing to click.
            assert!(changed || matches!(tab, Tab::Words | Tab::Snippets | Tab::Apps | Tab::Help), "{title}");
        }
    }

    #[test]
    fn the_command_line_opens_a_set_or_the_list() {
        let (mut w, _) = window(Mode::Settings, Tab::Languages, settings::get());
        w.go_to("words:uk-it");
        assert_eq!((w.tab, w.slang.open.map(|s| s.id)), (Tab::Slang, Some("uk-it")));
        w.go_to("slang:uk-it");
        assert_eq!((w.tab, w.slang.open.map(|s| s.id)), (Tab::Slang, Some("uk-it")));
        for at in ["words", "words:nope"] {
            w.go_to(at);
            assert_eq!((w.tab, w.slang.open.map(|s| s.id)), (Tab::Words, None), "{at}");
        }
    }

    /// A tile goes to its tab in the same window.
    #[test]
    fn a_tile_opens_its_tab() {
        let (mut w, ctx) = window(Mode::Settings, Tab::Help, settings::get());
        draw(&mut w, &ctx, vec![]);
        for (feature, tab) in [("hands-free", Tab::Dictation), ("slang", Tab::Slang), ("snippets", Tab::Snippets), ("rules", Tab::Apps), ("rewrite", Tab::Ai), ("learning", Tab::Help)] {
            w.tab = Tab::Help;
            draw(&mut w, &ctx, vec![]);
            let at = ctx.read_response(egui::Id::unique(("feature", feature))).unwrap().rect.center();
            draw(&mut w, &ctx, click(at));
            assert_eq!(w.tab, tab, "{feature}");
        }
    }

    #[test]
    fn the_arrows_walk_the_menu() {
        let (mut w, ctx) = window(Mode::Settings, Tab::Languages, settings::get());
        let key = |key| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }];
        draw(&mut w, &ctx, vec![]);
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique(("tab", 0))));
        draw(&mut w, &ctx, vec![]);
        for (press, tab) in [(egui::Key::ArrowDown, Tab::Dictation), (egui::Key::ArrowDown, Tab::Talks), (egui::Key::ArrowUp, Tab::Dictation), (egui::Key::ArrowUp, Tab::Languages), (egui::Key::ArrowUp, Tab::Help)] {
            draw(&mut w, &ctx, key(press));
            draw(&mut w, &ctx, vec![]);
            assert_eq!(w.tab, tab, "{press:?}");
        }
        // Every name the command line may give.
        for (tab, _, id) in Tab::ALL {
            assert_eq!(Tab::named(id), tab);
        }
        assert_eq!(Tab::named("nope"), Tab::Languages);
    }

    #[test]
    fn ctrl_f_goes_to_the_search_and_esc_empties_it() {
        let (mut w, ctx) = window(Mode::Settings, Tab::Languages, settings::get());
        let key = |key, modifiers| vec![egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
        draw(&mut w, &ctx, vec![]);
        let command = egui::Modifiers { ctrl: true, command: true, ..Default::default() };
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SIZE)), events: key(egui::Key::F, command), focused: true, ..Default::default() };
        _ = ctx.run_ui(input, |ui| w.draw(ui));
        draw(&mut w, &ctx, vec![egui::Event::Text("hands".into())]);
        assert_eq!(w.query, "hands");
        draw(&mut w, &ctx, key(egui::Key::Escape, Default::default()));
        assert_eq!(w.query, "");
    }

    /// Two languages, and the keys pressed for the first one, without the system's keyboard.
    fn choosing() -> (Window, egui::Context, impl Fn(&str, bool)) {
        let binds = vec![Bind { key: Hotkey::first(0).unwrap(), lang: "en".into() }, Bind { key: Hotkey::first(1).unwrap(), lang: "uk".into() }];
        let (mut w, ctx) = window(Mode::Settings, Tab::Languages, Settings { binds, undo_key: None, ..settings::get() });
        draw(&mut w, &ctx, vec![]);
        // The first button: found by clicking down the column the buttons are in.
        for y in (40..200).step_by(8) {
            draw(&mut w, &ctx, click(egui::pos2(SIZE.x - 160.0, y as f32)));
            if w.choosing.is_some() {
                break;
            }
        }
        assert_eq!(w.choosing.as_ref().map(|c| c.slot), Some(Slot::Lang(0)));
        let keys = w.choosing.as_ref().and_then(|c| c.spare.clone()).unwrap();
        (w, ctx, move |name: &str, down| {
            let code = KEYS.iter().find(|k| k.name == name).unwrap().code;
            _ = keys.send((code, down));
        })
    }

    #[test]
    fn a_key_is_chosen_by_pressing_it() {
        let (mut w, ctx, press) = choosing();
        let held = [if cfg!(target_os = "macos") { "Left Option" } else { "Left Alt" }, "Space"];
        press(held[0], true);
        press(held[1], true);
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_some()); // until one is let go
        press(held[1], false);
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_none());
        assert_eq!(w.s.binds[0].key, Hotkey { with: ALT, code: Hotkey::named("Space").unwrap().code });
    }

    #[test]
    fn a_key_that_cannot_be_used_is_explained_and_another_awaited() {
        let (mut w, ctx, press) = choosing();
        press("D", true);
        press("D", false);
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_some() && matches!(&w.note, Some((Slot::Lang(0), Note::Bad(e))) if e.starts_with("You type with D")));
        // A click elsewhere gives up, and the complaint goes with it.
        draw(&mut w, &ctx, click(egui::pos2(230.0, 660.0)));
        assert!(w.choosing.is_none() && w.note.is_none());
        assert_eq!(w.s.binds[0].key, Hotkey::first(0).unwrap());
    }

    #[test]
    fn a_taken_key_can_be_swapped() {
        let (mut w, ctx, press) = choosing();
        let other = Hotkey::first(1).unwrap();
        let button = w.choosing.as_ref().and_then(|c| c.button).unwrap();
        press(&other.name(), true);
        press(&other.name(), false);
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_none());
        assert_eq!(w.note, Some((Slot::Lang(0), Note::Taken(other, Slot::Lang(1)))));
        assert_eq!(w.s.binds[1].key, other); // nothing moves without a click
        // "Swap them" is at the right, under the row.
        draw(&mut w, &ctx, click(egui::pos2(SIZE.x - 60.0, button.center().y + 38.0)));
        assert_eq!((w.s.binds[0].key, w.s.binds[1].key), (other, Hotkey::first(0).unwrap()));
        assert_eq!(w.note, None);
    }

    #[test]
    fn choosing_ends_by_itself_too() {
        // Esc, the window left, another tab, and too long a wait.
        let (mut w, ctx, press) = choosing();
        press(if cfg!(target_os = "macos") { "Left Control" } else { "Left Ctrl" }, true);
        draw(&mut w, &ctx, vec![]);
        let esc = crate::keys::Recorder::default().event(if cfg!(windows) { 0x1B } else if cfg!(target_os = "macos") { 53 } else { 9 }, true);
        assert_eq!(esc, crate::keys::Pressed::Escaped);
        _ = w.choosing.as_ref().unwrap().spare.as_ref().unwrap().send((if cfg!(windows) { 0x1B } else if cfg!(target_os = "macos") { 53 } else { 9 }, true));
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_none());
        assert_eq!(w.s.binds[0].key, Hotkey::first(0).unwrap());

        let (mut w, ctx, _) = choosing();
        w.tab = Tab::Help;
        draw(&mut w, &ctx, vec![]);
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_none());

        let (mut w, ctx, _) = choosing();
        w.choosing.as_mut().unwrap().since -= choose::CHOOSE_FOR;
        draw(&mut w, &ctx, vec![]);
        assert!(w.choosing.is_none());

        if !cfg!(target_os = "linux") {
            let (mut w, ctx, _) = choosing();
            _ = ctx.run_ui(egui::RawInput { focused: false, ..Default::default() }, |ui| w.follow_keys(ui.ctx()));
            assert!(w.choosing.is_none());
        }
    }

    #[test]
    fn reset_gives_the_first_key_back() {
        let binds = vec![Bind { key: Hotkey::first(5).unwrap(), lang: "en".into() }];
        let (mut w, ctx) = window(Mode::Settings, Tab::Languages, Settings { binds, undo_key: Hotkey::named("F9"), ..settings::get() });
        // The links are left of the buttons.
        for y in (40..400).step_by(6) {
            for x in (SIZE.x as u32 - 300..SIZE.x as u32 - 200).step_by(10) {
                draw(&mut w, &ctx, click(egui::pos2(x as f32, y as f32)));
            }
        }
        assert_eq!((w.s.binds[0].key, w.s.undo_key), (Hotkey::first(0).unwrap(), None));
    }


    #[test]
    fn the_last_texts_come_packed_or_as_one() {
        let two = ["one".to_string(), "two".to_string()];
        assert_eq!(last_texts(&recent::pack(&two)), two);
        assert_eq!(last_texts("[a note]"), ["[a note]"]);
        assert!(last_texts("").is_empty() && last_texts(&recent::pack(&[])).is_empty());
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
    fn the_undo_key_is_not_given_to_a_language() {
        let s = Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: "en".into() }], undo_key: Hotkey::first(1), ..settings::get() };
        assert_eq!(s.free_key(), Hotkey::first(2));
    }
}
