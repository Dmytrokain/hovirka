use std::path::PathBuf;

use crate::talk::store::{Change, Keep, Store, Talk, format, parse};
use crate::talk::sum::{Point, Summary, Task};
use crate::talk::wire::{self, Now, Order};
use crate::talk::{Line, Who};

/// A folder of its own for each test, gone afterwards.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("hovirka-talks-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&d);
        Dir(d)
    }

    fn store(&self) -> Store {
        Store { folder: self.0.clone() }
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        _ = std::fs::remove_dir_all(&self.0);
    }
}

fn line(who: Who, from: f32, text: &str) -> Line {
    Line { who, from, to: from + 2.0, lang: "uk".into(), text: text.into() }
}

fn summary() -> Summary {
    Summary {
        short: "Макети\tготові.\nМайже.".into(),
        points: vec![Point { text: "Екран\tготовий".into(), at: Some(9.25) }, Point { text: "Тексти ні".into(), at: None }],
        agreed: vec![Point { text: "Показати \\ в п’ятницю".into(), at: Some(33.5) }],
        todo: vec![Task { who: "Олена".into(), what: Point { text: "Надіслати".into(), at: None } }],
        by: "Claude".into(),
        made: "2027-01-01 11:27".into(),
    }
}

#[test]
fn everything_comes_back() {
    let d = Dir::new("back");
    let s = d.store();
    let id = s.begin("2027-01-01 11:02").unwrap();
    let odd = "Рядок\nіз\tтабом, \\n і \\ та ='\"\r";
    for c in [
        Change::Said(line(Who::Me, 4.0, "Привіт!")),
        Change::Said(line(Who::Others, 9.25, odd)),
        Change::Title("Макети\nдо п’ятниці".into()),
        Change::Name(Who::Others, "Олена".into()),
        Change::Fix(0, "Привіт, Олено!".into()),
        Change::Summary(summary()),
        Change::Ended(1440.0),
    ] {
        let f = format(&c);
        assert!(f.ends_with('\n') && f.matches('\n').count() == 1, "{f:?}");
        s.add(&id, &c).unwrap();
    }
    let t = s.read(&id).unwrap();
    assert_eq!((t.id.as_str(), t.began.as_str(), t.me.as_str(), t.others.as_str()), (id.as_str(), "2027-01-01 11:02", "", "Олена"));
    assert_eq!(t.title, "Макети до п’ятниці"); // a title is one line
    assert_eq!(t.lines, [line(Who::Me, 4.0, "Привіт, Олено!"), line(Who::Others, 9.25, odd)]);
    assert_eq!((t.summary.clone(), t.ended, t.secs()), (Some(summary()), Some(1440.0), 1440.0));
}

#[test]
fn a_summary_from_before_the_key_points_is_still_read() {
    let t = parse("x", "summary\tКоротко\tClaude\t2027-01-01 11:27\t1\tПоказати\t33.5\tОлена\tНадіслати\t\n");
    let s = t.summary.unwrap();
    assert_eq!((s.short.as_str(), s.points.len(), s.agreed.len(), s.todo.len()), ("Коротко", 0, 1, 1));
    assert_eq!((s.agreed[0].at, s.todo[0].what.text.as_str()), (Some(33.5), "Надіслати"));
}

/// The last words of one side are recognized later than the first of the other.
#[test]
fn lines_are_in_the_order_they_were_said() {
    let d = Dir::new("order");
    let s = d.store();
    let id = s.begin("2027-01-01 11:02").unwrap();
    for c in [Change::Said(line(Who::Me, 5.0, "b")), Change::Said(line(Who::Others, 1.0, "a")), Change::Said(line(Who::Me, 9.0, "c"))] {
        s.add(&id, &c).unwrap();
    }
    // A place is that in the order shown.
    s.add(&id, &Change::Fix(0, "A".into())).unwrap();
    s.add(&id, &Change::Fix(7, "nowhere".into())).unwrap();
    // One said before the corrected line, but recognized after the correction, doesn't move it.
    s.add(&id, &Change::Said(line(Who::Me, 0.5, "0"))).unwrap();
    let t = s.read(&id).unwrap();
    assert_eq!(t.lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["0", "A", "b", "c"]);
    assert_eq!((t.ended, t.secs()), (None, 11.0));
}

#[test]
fn a_broken_file_gives_what_it_can() {
    let good = format(&Change::Said(line(Who::Me, 4.0, "Привіт!")));
    let half: String = format(&Change::Said(line(Who::Me, 8.0, "Бувай"))).chars().take(6).collect();
    let t = parse("x", &format!("\u{0}\u{0}\n{good}щось інше\n\n{good}{half}"));
    assert_eq!(t.lines.len(), 2);
    assert_eq!(parse("x", "").lines, []);
    // A time that is no number would break the order of the lines.
    for bad in ["NaN", "inf", "-5"] {
        assert!(parse("x", &good.replacen('4', bad, 1)).lines.iter().all(|l| l.from.is_finite() && l.from >= 0.0), "{bad}");
    }
}

#[test]
fn the_list_begins_with_the_newest() {
    let d = Dir::new("list");
    let s = d.store();
    assert_eq!(s.all(), []);
    let ids: Vec<String> = ["2026-12-31 23:59", "2027-01-02 09:00", "2027-01-01 11:02", "2027-01-01 11:02"].iter().map(|t| s.begin(t).unwrap()).collect();
    assert!(ids.iter().all(|a| ids.iter().filter(|b| *b == a).count() == 1));
    std::fs::write(d.0.join("notes.txt"), "not ours").unwrap();
    let began: Vec<String> = s.all().into_iter().map(|t| t.began).collect();
    assert_eq!(began, ["2027-01-02 09:00", "2027-01-01 11:02", "2027-01-01 11:02", "2026-12-31 23:59"]);
    s.delete(&ids[1]).unwrap();
    assert!(s.read(&ids[1]).is_none() && s.all().len() == 3);
}

/// An id comes from another process, so it must not lead out of the folder.
#[test]
fn an_id_is_only_a_name() {
    let d = Dir::new("id");
    let s = Store { folder: d.0.join("talks") };
    s.begin("2027-01-01 11:02").unwrap();
    std::fs::write(d.0.join("other.talk"), "x").unwrap();
    std::fs::write(d.0.join("other"), "x").unwrap();
    for id in ["../other", "..\\other", "", ".", "..", "/other", "C:other", "other\0"] {
        assert!(s.read(id).is_none() && s.delete(id).is_err() && s.add(id, &Change::Ended(1.0)).is_err(), "{id:?}");
    }
    assert!(d.0.join("other.talk").exists() && d.0.join("other").exists());
}

#[test]
fn old_ones_go_when_the_user_wants_it() {
    let d = Dir::new("keep");
    let s = d.store();
    let fresh = || {
        s.all().iter().for_each(|t| s.delete(&t.id).unwrap());
        ["2026-12-01 10:00", "2026-12-02 10:00", "2027-01-01 11:02"].map(|t| s.begin(t).unwrap())
    };
    let today = 20_819; // 2027-01-01
    let left = |keep, quitting, now: Option<usize>| {
        let ids = fresh();
        s.forget(keep, today, quitting, now.map(|i| ids[i].as_str()));
        ids.map(|id| s.read(&id).is_some())
    };
    assert_eq!(left(Keep::Always, true, None), [true, true, true]);
    assert_eq!(left(Keep::Month, false, None), [false, true, true]);
    assert_eq!(left(Keep::Month, false, Some(0)), [true, true, true]);
    assert_eq!(left(Keep::Session, false, None), [true, true, true]);
    assert_eq!(left(Keep::Session, true, None), [false, false, false]);
}

#[test]
fn can_be_taken_elsewhere_as_text() {
    let mut t = Talk { title: "Макети".into(), others: "Олена".into(), lines: vec![line(Who::Me, 4.0, "Привіт!"), line(Who::Others, 3725.0, "Бувай")], ..Talk::default() };
    let x = t.text();
    assert!(x.starts_with("Макети\n") && x.contains("00:04") && x.contains("Привіт!") && x.contains("1:02:05") && x.contains("Олена"), "{x}");
    assert!(!x.contains("Claude"));
    t.summary = Some(summary());
    let x = t.text();
    // Whoever gets it must see that a machine wrote it.
    let (ai, short) = (x.find("Claude").unwrap(), x.find("готові.").unwrap());
    assert!(ai < short, "{x}");
}

#[test]
fn the_window_and_the_app_hear_each_other() {
    let d = Dir::new("wire");
    std::fs::create_dir_all(&d.0).unwrap();
    assert_eq!((wire::take(&d.0), wire::now(&d.0)), (None, Now::default()));
    wire::ask(&d.0, &Order::Start).unwrap();
    wire::ask(&d.0, &Order::Finish).unwrap();
    assert_eq!(wire::take(&d.0), Some(Order::Finish));
    assert_eq!(wire::take(&d.0), None);
    let now = Now { id: "x".into(), recording: true, finishing: true, paused: true, secs: 12.5, levels: [0.25, 0.5], others_quiet: true, problem: "Мікрофон\nзник".into() };
    wire::tell(&d.0, &now).unwrap();
    assert_eq!(wire::now(&d.0), now);
    // The two files aren't conversations.
    assert_eq!(d.store().all(), []);
}

/// The app ended in the middle: the window mustn't show that it's recording, and it mustn't start when it comes back.
#[test]
fn old_words_between_them_mean_nothing() {
    let d = Dir::new("old");
    std::fs::create_dir_all(&d.0).unwrap();
    wire::ask(&d.0, &Order::Start).unwrap();
    wire::tell(&d.0, &Now { id: "x".into(), recording: true, ..Now::default() }).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for f in std::fs::read_dir(&d.0).unwrap() {
        std::fs::File::options().write(true).open(f.unwrap().path()).unwrap().set_modified(old).unwrap();
    }
    assert!(!wire::now(&d.0).recording);
    assert_eq!(wire::now(&d.0).id, "x");
    assert_eq!(wire::take(&d.0), None);
}
