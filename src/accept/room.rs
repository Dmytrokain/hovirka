use std::path::PathBuf;

use super::screen::Screen;
use crate::cloud::Service;
use crate::settings::{self, Settings};
use crate::talk::store::{Change, Store};
use crate::talk::sum::{Point, Summary, Task};
use crate::talk::tidy::Tidy;
use crate::talk::wire::{self, Now, Order};
use crate::talk::{Line, Who};
use crate::talk_window::TalkWindow;

struct Room {
    folder: PathBuf,
    store: Store,
    window: TalkWindow,
    screen: Screen,
}

impl Drop for Room {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn said(who: Who, from: f32, text: &str) -> Change {
    Change::Said(Line { who, from, to: from + 2.0, lang: "en".into(), text: text.into() })
}

impl Room {
    /// With two conversations: a full one with no summary, and an older one without a name.
    fn new(name: &str, s: Settings) -> (Room, String) {
        let folder = std::env::temp_dir().join(format!("hovirka-room-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let store = Store { folder: folder.clone() };
        let old = store.begin("2026-12-28 10:00").unwrap();
        store.add(&old, &said(Who::Me, 1.0, "An old one.")).unwrap();
        store.add(&old, &Change::Ended(720.0)).unwrap();
        let id = store.begin("2027-01-01 11:02").unwrap();
        for c in [Change::Title("Mockups".into()), said(Who::Me, 4.0, "Are we on time?"), said(Who::Others, 9.0, "The main screen is ready."), Change::Ended(1440.0)] {
            store.add(&id, &c).unwrap();
        }
        let window = TalkWindow::new(folder.clone(), s);
        let mut r = Room { folder, store, window, screen: Screen::new(900.0, 620.0) };
        r.rest();
        (r, id)
    }

    fn rest(&mut self) {
        self.screen.rest(&mut |ui| self.window.draw(ui));
    }

    fn click(&mut self, text: &str) {
        self.screen.click(text, &mut |ui| self.window.draw(ui));
    }

    fn write(&mut self, text: &str) {
        self.screen.write(text, &mut |ui| self.window.draw(ui));
    }

    fn shows(&self, all: &[&str]) {
        for t in all {
            assert!(self.screen.has(t), "{t:?} isn't among {:?}", self.screen.texts.iter().map(|t| &t.0).collect::<Vec<_>>());
        }
    }
}

fn plain() -> Settings {
    settings::parse("hold=Right Alt|en\nservice=claude\ncloud=1")
}

#[test]
fn shows_what_was_said() {
    let (mut r, _) = Room::new("shows", plain());
    r.shows(&["New conversation", "Mockups", "24 min", "12 min", "The texts stay on this computer only. No sound is kept."]);
    r.click("Mockups");
    r.shows(&["00:04", "Are we on time?", "00:09", "The main screen is ready.", "Me", "Others"]);
    assert!(!r.screen.has("An old one."));
    r.click("Copy");
    assert_eq!(r.screen.copied.as_deref(), r.store.read(&r.store.all()[0].id).map(|t| t.text()).as_deref());
}

#[test]
fn words_and_names_can_be_corrected() {
    let (mut r, id) = Room::new("corrects", plain());
    r.click("Mockups");
    r.click("The main screen is ready.");
    // One said earlier is recognized only now: the correction still goes to the right line.
    r.store.add(&id, &said(Who::Me, 1.0, "Hello!")).unwrap();
    r.write("The main screen is red.");
    let t = r.store.read(&id).unwrap();
    assert_eq!(t.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Hello!", "Are we on time?", "The main screen is red."]);
    r.click("Change a name");
    r.write("Olena");
    let t = r.store.read(&id).unwrap();
    assert!(t.others == "Olena" && t.me.is_empty(), "{t:?}"); // the others' box has the focus
    r.shows(&["Olena"]);
    // The heading, not the list's row, which is further down.
    let heading = r.screen.texts.iter().filter(|t| t.0 == "Mockups").map(|t| t.1.center()).max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    r.screen.click_at(heading, &mut |ui| r.window.draw(ui));
    r.write("Screens");
    assert_eq!(r.store.read(&id).unwrap().title, "Screens");
    // The pencil beside it does the same.
    let heading = r.screen.texts.iter().filter(|t| t.0 == "Screens").map(|t| t.1).max_by(|a, b| a.left().total_cmp(&b.left())).unwrap();
    r.screen.click_at(heading.right_center() + eframe::egui::vec2(18.0, 0.0), &mut |ui| r.window.draw(ui));
    r.write("Drawings");
    assert_eq!(r.store.read(&id).unwrap().title, "Drawings");
}

#[test]
fn nothing_is_deleted_with_one_click() {
    let (mut r, id) = Room::new("deletes", plain());
    r.click("Mockups");
    r.click("Delete");
    assert!(r.store.read(&id).is_some());
    r.shows(&["Delete this conversation for good?"]);
    r.click("Keep it");
    r.click("Delete");
    r.click("Delete it");
    assert!(r.store.read(&id).is_none() && r.store.all().len() == 1);
    assert!(!r.screen.has("Mockups"));
}

#[test]
fn asks_the_app_to_record() {
    let (mut r, _) = Room::new("asks", plain());
    r.click("New conversation");
    r.shows(&["Conversation language", "Tell the others that you record", "Me: microphone", "Others: computer sound"]);
    r.click("Copy a message");
    assert!(r.screen.copied.as_ref().is_some_and(|t| t.len() > 20));
    r.click("Start recording");
    assert_eq!(wire::take(&r.folder), Some(Order::Start));
    // The app has begun.
    let id = r.store.begin("2027-01-02 09:00").unwrap();
    let mut now = Now { id: id.clone(), recording: true, secs: 72.0, levels: [0.6, 0.0], ..Now::default() };
    wire::tell(&r.folder, &now).unwrap();
    r.store.add(&id, &said(Who::Me, 4.0, "Good morning!")).unwrap();
    r.rest();
    r.shows(&["01:12", "Recording", "Good morning!"]);
    assert!(!r.screen.has("The others weren't heard for a minute"));
    // Reading another one, it's seen that this one is still being recorded, and how to get back.
    r.click("Mockups");
    r.shows(&["01:12 · recording"]);
    assert!(!r.screen.has("Pause"));
    r.click("Back to the recording");
    r.click("Pause");
    assert_eq!(wire::take(&r.folder), Some(Order::Pause));
    (now.paused, now.others_quiet) = (true, true);
    now.problem = "Microphone: gone".into();
    wire::tell(&r.folder, &now).unwrap();
    r.rest();
    r.shows(&["Paused", "The others weren't heard for a minute", "Microphone: gone"]);
    r.click("Resume");
    assert_eq!(wire::take(&r.folder), Some(Order::Resume));
    r.click("Finish");
    assert_eq!(wire::take(&r.folder), Some(Order::Finish));
    // Once it's over, it's there to read.
    r.store.add(&id, &Change::Ended(75.0)).unwrap();
    wire::tell(&r.folder, &Now { id, ..Now::default() }).unwrap();
    r.rest();
    r.shows(&["Good morning!", "Delete"]);
    assert!(!r.screen.has("Finish"));
}

#[test]
fn reminds_only_if_wanted() {
    let (mut r, _) = Room::new("reminds", Settings { talk_remind: false, ..plain() });
    r.click("New conversation");
    assert!(r.screen.has("Start recording") && !r.screen.has("Tell the others that you record"));
}

/// The tidied words are shown, copied and corrected apart from those that were said.
#[test]
fn both_texts_can_be_read() {
    let (mut r, id) = Room::new("tidies", plain());
    r.click("Mockups");
    r.shows(&["Tidy up the text", "goes to Claude"]);
    let lines = vec![Line { who: Who::Others, from: 4.0, to: 11.0, lang: "en".into(), text: "On time, and the screen is ready.".into() }];
    r.store.add(&id, &Change::Tidied(Tidy { lines, by: "Claude".into(), made: "2027-01-01 11:27".into() })).unwrap();
    r.rest();
    r.shows(&["Tidied up by AI: Claude", "On time, and the screen is ready."]);
    assert!(!r.screen.has("Are we on time?"));
    r.click("On time, and the screen is ready.");
    r.write("All is ready.");
    r.click("Copy");
    assert!(r.screen.copied.as_ref().is_some_and(|t| t.contains("All is ready.") && t.contains("by AI") && !t.contains("Are we on time?")));
    // The correction isn't lost with one click.
    r.click("Make it again");
    r.shows(&["Your corrections in this text will be lost"]);
    r.click("Keep it");
    assert!(!r.screen.has("Tidying up, part"));
    r.click("Make it again");
    r.click("Yes, make it");
    r.shows(&["Tidying up, part"]);
    r.click("Original");
    r.shows(&["Are we on time?", "The main screen is ready."]);
    r.click("Copy");
    assert!(r.screen.copied.as_ref().is_some_and(|t| t.contains("Are we on time?") && !t.contains("AI")));
}

/// Anyone who sees or gets the summary must see that a machine wrote it, and nobody's words may go out unasked.
#[test]
fn the_summary_says_it_is_by_ai() {
    let (mut r, id) = Room::new("sums", plain());
    r.click("Mockups");
    r.shows(&["AI"]); // on the tab already
    r.click("Summary");
    r.shows(&["Make a summary", "Claude"]);
    let s = Summary {
        short: "The mockups are nearly ready.".into(),
        points: vec![Point { text: "One screen is left".into(), at: None }],
        agreed: vec![Point { text: "Show them on Friday".into(), at: Some(9.0) }],
        todo: vec![Task { who: "Others".into(), what: Point { text: "Send the mockups".into(), at: Some(4.0) } }],
        by: "Claude".into(),
        made: "2027-01-01 11:27".into(),
    };
    r.store.add(&id, &Change::Summary(s)).unwrap();
    r.rest();
    r.shows(&["Made by AI", "The mockups are nearly ready.", "Key points", "One screen is left", "Agreed", "Show them on Friday", "To do", "Send the mockups", "Claude"]);
    r.click("Copy");
    assert!(r.screen.copied.as_ref().unwrap().contains("Made by AI"));
    // And only that: it may be for someone who isn't to read the rest.
    assert!(!r.screen.copied.as_ref().unwrap().contains("The main screen is ready."));
    r.shows(&["Copied"]);
    // What is done stays done.
    r.click("Send the mockups");
    assert_eq!(r.store.read(&id).unwrap().done, [0]);
    r.click("Make it again");
    r.shows(&["Your ticks will be lost"]);
    r.click("Keep it");
    // A time leads to the words.
    r.click("00:09");
    r.shows(&["The main screen is ready."]);
}

/// With rewriting off or no service chosen nothing could be sent, so the window says what to do instead.
#[test]
fn without_ai_it_says_what_to_do() {
    let (mut r, _) = Room::new("noai", Settings { service: Service::Server, server: String::new(), ..plain() });
    r.click("Mockups");
    r.click("Summary");
    assert!(!r.screen.has("Make a summary"));
    r.shows(&["Open the AI settings"]);
    r.click("Conversation");
    r.shows(&["Open the AI settings"]);
}
