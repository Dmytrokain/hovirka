use eframe::egui::Pos2;

use super::*;
use crate::demo::{View, talk::Scene};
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
