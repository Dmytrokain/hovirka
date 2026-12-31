use std::time::Duration;

use crate::cloud::Service;
use crate::demo::{Demo, Look, Options, Stage, View};
use crate::slang::{Chosen, SETS};
use crate::tr::{self, Ui};

fn options() -> Options {
    Options { commands: true, fillers: true, name: String::new(), service: Service::Claude, say: String::new(), types: String::new(), slang: Chosen::NONE }
}

fn watch(s: &mut Stage, o: &Options, from: u64, to: u64) -> Vec<View> {
    (from..to).step_by(40).map(|t| s.view(o, Duration::from_millis(t))).collect()
}

/// Every set plays its own sentence, and what is slang in it is marked in the typed text.
#[test]
#[ignore = "1.1"]
fn slang_is_marked_where_it_is_typed() {
    for (i, set) in SETS.iter().enumerate() {
        let mut s = Stage::new(&[Demo::Hold], false, Duration::ZERO);
        s.play(Demo::Slang(i), Duration::ZERO);
        let all = watch(&mut s, &options(), 0, 9000);
        // Half a word is never cut within a letter, and nothing is marked before it's typed.
        for v in &all {
            assert!(v.marks.iter().all(|m| v.typed.get(m.clone()).is_some_and(|t| !t.is_empty())), "{}: {v:?}", set.id);
        }
        let end = all.last().unwrap();
        let example = set.example(&Chosen::NONE);
        assert_eq!(end.typed, example.iter().map(|p| p.0.as_str()).collect::<String>());
        assert_eq!(end.marks.iter().map(|m| &end.typed[m.clone()]).collect::<Vec<_>>(), example.iter().filter(|p| p.1).map(|p| p.0.as_str()).collect::<Vec<_>>());
        assert_eq!(end.lang, set.lang.to_uppercase());
    }
    // Others have none.
    let mut s = Stage::new(&[Demo::Hold], false, Duration::ZERO);
    assert!(watch(&mut s, &options(), 0, 9000).iter().all(|v| v.marks.is_empty()));
}

#[test]
#[ignore = "1.1"]
fn slang_is_written_as_the_user_has_it() {
    let mut o = options();
    o.slang.write_latin(&SETS[0], true);
    let mut s = Stage::new(&[Demo::Hold], true, Duration::ZERO);
    s.play(Demo::Slang(0), Duration::ZERO);
    let v = s.view(&o, Duration::ZERO);
    assert!(v.typed.contains("pull request") && v.typed.is_ascii() == false, "{}", v.typed);
}

/// The first step shows both ways of speaking, and rests where the user can hold the key.
#[test]
#[ignore = "1.1"]
fn holding_and_hands_free_share_a_step() {
    let mut s = Stage::new(&[Demo::Hold, Demo::Free], false, Duration::ZERO);
    let all = watch(&mut s, &options(), 0, 60_000);
    assert!(all.iter().any(|v| v.demo == Demo::Free));
    assert_eq!((all.last().unwrap().demo, all.last().unwrap().moving), (Demo::Hold, false));
}

/// In Ukrainian the stage speaks Ukrainian, and shows commands that work in it.
#[test]
#[ignore = "1.1"]
fn the_stage_speaks_the_language_of_the_windows() {
    tr::set(Ui::Ukrainian);
    let latin = |v: &View| v.typed.chars().any(|c| c.is_ascii_alphabetic());
    for d in [Demo::Hold, Demo::Free, Demo::Line, Demo::Um, Demo::Undo, Demo::Snippet, Demo::Friendlier, Demo::Shorter] {
        let mut s = Stage::new(&[Demo::Hold], false, Duration::ZERO);
        s.play(d, Duration::ZERO);
        let all = watch(&mut s, &options(), 0, 12_000);
        assert!(all.iter().all(|v| !latin(v) && v.lang == "UK"), "{d:?}: {:?}", all.last().unwrap().typed);
        assert!(all.iter().all(|v| v.hint.is_empty() || !v.hint.is_ascii()), "{d:?}");
        let command: Vec<&str> = all.iter().flat_map(|v| &v.words).filter(|w| w.look == Look::Command).map(|w| w.text.as_str()).collect();
        assert_eq!(!command.is_empty(), matches!(d, Demo::Line | Demo::Undo | Demo::Friendlier | Demo::Shorter), "{d:?}");
    }
    // It really is a command.
    assert!(crate::text::commands::apply("Привіт, Олено, новий рядок, звіт готовий.", "uk").contains('\n'));
}
