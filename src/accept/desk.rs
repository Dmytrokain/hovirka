use std::path::PathBuf;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use crate::icon::{self, State};
use crate::settings::{self, Settings};
use crate::talk::desk::{Control, Desk};
use crate::talk::record::Event;
use crate::talk::store::{Keep, Store};
use crate::talk::wire::Order;
use crate::talk::{Line, Who};

struct Fake(Arc<Mutex<Vec<&'static str>>>);

impl Control for Fake {
    fn pause(&self, on: bool) {
        self.0.lock().unwrap().push(if on { "pause" } else { "resume" });
    }

    fn finish(&self) {
        self.0.lock().unwrap().push("finish");
    }
}

struct Room {
    folder: PathBuf,
    store: Store,
    desk: Desk,
    told: Arc<Mutex<Vec<&'static str>>>,
    events: Option<Sender<Event>>,
}

impl Room {
    fn new(name: &str) -> Room {
        let folder = std::env::temp_dir().join(format!("hovirka-desk-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let store = Store { folder: folder.clone() };
        Room { folder, desk: Desk::new(store.clone()), store, told: Arc::default(), events: None }
    }

    fn order(&mut self, o: Order) {
        let (told, events) = (self.told.clone(), &mut self.events);
        self.desk.order(o, "2027-01-01 11:02", |tx| {
            told.lock().unwrap().push("start");
            *events = Some(tx);
            Ok(Box::new(Fake(told.clone())))
        });
    }

    fn event(&mut self, e: Event) {
        self.events.as_ref().unwrap().send(e).unwrap();
        self.desk.poll();
    }

    fn told(&self) -> Vec<&'static str> {
        std::mem::take(&mut self.told.lock().unwrap())
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn said(from: f32, text: &str) -> Event {
    Event::Line(Line { who: Who::Others, from, to: from + 1.0, lang: "uk".into(), text: text.into() })
}

#[test]
#[ignore = "1.3"]
fn writes_down_what_is_said_at_once() {
    let mut r = Room::new("write");
    assert!(!r.desk.listening() && !r.desk.now().recording);
    r.order(Order::Start);
    assert!(r.desk.listening() && r.desk.now().recording);
    let id = r.desk.now().id.clone();
    r.event(Event::Now { secs: 3.0, levels: [0.5, 0.25], others_quiet: true });
    assert_eq!((r.desk.now().secs, r.desk.now().levels, r.desk.now().others_quiet), (3.0, [0.5, 0.25], true));
    r.event(said(1.0, "Привіт"));
    // On the disk already, as the app could end any moment.
    assert_eq!(r.store.read(&id).unwrap().lines.len(), 1);
    r.order(Order::Finish);
    // The microphone is closed, but the last words are still being recognized.
    assert!(!r.desk.listening() && r.desk.finishing());
    r.event(said(5.0, "Бувай"));
    r.event(Event::Ended(6.5, None));
    assert!(!r.desk.finishing() && !r.desk.now().recording);
    let t = r.store.read(&id).unwrap();
    assert_eq!((t.lines.len(), t.ended, t.began.as_str()), (2, Some(6.5), "2027-01-01 11:02"));
    assert_eq!(r.told(), ["start", "finish"]);
    assert_eq!(r.desk.now().id, id); // what the window shows then
}

#[test]
#[ignore = "1.3"]
fn orders_in_a_strange_order_do_no_harm() {
    let mut r = Room::new("orders");
    for o in [Order::Pause, Order::Resume, Order::Finish] {
        r.order(o);
    }
    assert_eq!((r.told(), r.store.all().len()), (vec![], 0));
    r.order(Order::Start);
    r.order(Order::Start);
    r.order(Order::Resume);
    r.order(Order::Pause);
    assert!(r.desk.now().paused && r.desk.now().recording && !r.desk.listening());
    r.order(Order::Pause);
    r.order(Order::Resume);
    assert!(!r.desk.now().paused && r.desk.listening());
    r.order(Order::Finish);
    r.order(Order::Finish);
    r.order(Order::Pause);
    // The next one waits until the last lines of this one are there.
    r.order(Order::Start);
    assert_eq!((r.told(), r.store.all().len()), (vec!["start", "pause", "resume", "finish"], 1));
    r.event(Event::Ended(2.0, None));
    r.order(Order::Start);
    assert_eq!((r.told(), r.store.all().len()), (vec!["start"], 2));
}

#[test]
#[ignore = "1.3"]
fn problems_are_told_and_lose_nothing() {
    let mut r = Room::new("problems");
    r.desk.order(Order::Start, "2027-01-01 11:02", |_| Err("Немає мікрофона".into()));
    assert!(!r.desk.now().recording && r.desk.now().problem == "Немає мікрофона" && !r.desk.listening());
    assert_eq!(r.store.all(), []); // no empty conversation is left behind
    r.order(Order::Start);
    assert_eq!(r.desk.now().problem, "");
    r.event(said(1.0, "Привіт"));
    r.event(Event::Problem("Навушники зникли".into()));
    assert!(r.desk.now().recording && r.desk.now().problem == "Навушники зникли");
    r.event(Event::Ended(4.0, Some("Модель зламалась".into())));
    assert!(!r.desk.now().recording && r.desk.now().problem == "Модель зламалась");
    // A thread that is gone without a word ends it, too.
    r.order(Order::Start);
    r.events = None;
    r.desk.poll();
    assert!(!r.desk.now().recording && !r.desk.listening() && !r.desk.now().problem.is_empty());
}

#[test]
#[ignore = "1.3"]
fn the_settings_are_kept() {
    let s = settings::parse("");
    assert_eq!((s.talk_lang, s.talk_remind, s.talk_echo, s.talk_keep), (None, true, true, Keep::Always));
    for keep in [Keep::Always, Keep::Month, Keep::Session] {
        let s = Settings { talk_lang: Some("en".into()), talk_remind: false, talk_echo: false, talk_keep: keep, ..settings::parse("") };
        let back = settings::parse(&settings::format(&s));
        assert_eq!((back.talk_lang.as_deref(), back.talk_remind, back.talk_echo, back.talk_keep), (Some("en"), false, false, keep));
    }
    // Written by hand, or by a newer version: nothing is ever deleted by mistake.
    assert_eq!(settings::parse("talk_keep = soon").talk_keep, Keep::Always);
}

/// Nobody may forget that it's recording, whatever else the icon shows.
#[test]
#[ignore = "1.3"]
fn a_red_dot_on_the_icon() {
    for size in [16, 22, 32, 44] {
        for state in [State::Idle, State::Listening, State::Thinking, State::Ai, State::Paused] {
            let plain = icon::draw(size, state, 0.3, [255; 3]);
            let mut dotted = plain.clone();
            icon::dot(&mut dotted, size);
            let red = |p: &[u8]| p[0] > 200 && p[1] < 120 && p[2] < 120 && p[3] > 200;
            let n = dotted.chunks(4).filter(|p| red(p)).count();
            assert!(n * 12 >= size * size && n * 4 <= size * size, "{size} {state:?}: {n}");
            // In the upper right; the rest stays as it was.
            let rest = |x: &[u8]| x.chunks(4).enumerate().filter(|(i, _)| i % size < size / 2 || i / size >= size * 5 / 8).flat_map(|(_, p)| p.to_vec()).collect::<Vec<_>>();
            assert_eq!(rest(&plain), rest(&dotted), "{size} {state:?}");
        }
    }
}
