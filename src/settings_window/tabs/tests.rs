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
    // not translated: names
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
    Settings { binds: binds.into(), undo_key: Some(key("Numpad 2")), styles: Vec::new(), name: "Jarvis".into(), heard: Vec::new(), cloud: true, ui: Some(Lang::Ukrainian), ..settings::get() } // not translated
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
    check("apps", texts(&mut w, &ctx, Window::rule_rows), &["telegram", "TelegramDesktop", "Telegram"]); // not translated
    check("look", texts(&mut w, &ctx, Window::look_tab), &[]);
    for (i, service) in crate::cloud::Service::ALL.into_iter().enumerate() {
        w.s.service = service;
        w.keys[i].saved = Some(service == crate::cloud::Service::Gpt);
        check("ai", texts(&mut w, &ctx, Window::ai_tab), &["Jarvis"]); // not translated
    }
    w.styles = Styles::of(&["for customers = short".into()]);
    check("a style", texts(&mut w, &ctx, Window::ai_tab), &["Jarvis", "for", "customers", "short"]); // not translated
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
    let clicks = [("M", 0), ("L", 0), ("XL", 0), ("1", 1), ("2", 1), ("Суцільне", 2), ("Світлі", 3), ("English", 4), ("Українська", 4)]; // not translated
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
