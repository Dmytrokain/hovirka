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
    assert!(w.choosing.is_some() && matches!(&w.note, Some((Slot::Lang(0), Note::Bad(e))) if e.starts_with("You type with D"))); // not translated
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
fn the_undo_key_is_not_given_to_a_language() {
    let s = Settings { binds: vec![Bind { key: Hotkey::first(0).unwrap(), lang: "en".into() }], undo_key: Hotkey::first(1), ..settings::get() };
    assert_eq!(s.free_key(), Hotkey::first(2));
}
