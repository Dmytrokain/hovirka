use crate::crash::{Report, harmless};

fn report() -> Report {
    Report {
        version: "1.3.0".into(),
        place: "src/talk/store.rs:212".into(),
        thread: "talk".into(),
        reason: "index out of bounds: the len is 3 but the index is 3".into(),
        calls: (0..60).map(|n| format!("hovirka+{:#x}", 0x1a2f40 + n * 64)).collect(),
    }
}

/// What a real failure says.
fn said(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
    let e = std::panic::catch_unwind(f).unwrap_err();
    e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap()
}

#[test]
fn what_was_said_is_never_in_it() {
    let secret = String::from("Пароль від banku: 1234 secret");
    for f in [0, 1, 2, 3, 4] {
        let s = secret.clone();
        let words = said(move || match f {
            0 => _ = s[..1].len(),
            1 => _ = s[..900].len(),
            2 => Err::<(), _>(s).unwrap(),
            3 => assert_eq!(s, "secret"),
            _ => Err::<(), _>(std::io::Error::other(s)).expect("no file"),
        });
        // Rust itself quotes only a letter of a text that is cut wrongly.
        assert!(words.contains("secret") || f < 2, "{words}");
        let kept = harmless(&words);
        assert!(["secret", "1234", "banku", "Пароль"].iter().all(|w| !kept.contains(w)) && (kept.ends_with('…') || f == 1), "{kept}");
    }
    assert_eq!(harmless("can't open C:\\Users\\Someone"), "can…");
    assert_eq!(harmless("no folder /home/someone"), "no folder…");
    assert_eq!(harmless("called `Option::unwrap()` on a `None` value"), "called `Option::unwrap()` on a `None` value");
    assert_eq!(harmless("index out of bounds: the len is 3 but the index is 3"), "index out of bounds: the len is 3 but the index is 3");
}

#[test]
fn survives_its_file() {
    let r = report();
    assert_eq!(Report::read(&r.write()), r);
    assert_eq!(Report::read(""), Report::default());
}

#[test]
fn the_address_has_all_that_is_shown() {
    let r = report();
    let text = r.text("Windows 11 (26300)");
    assert!(text.starts_with("Hovirka 1.3.0 · Windows 11 (26300)\nWhere: src/talk/store.rs:212, thread \"talk\"\nWhat: index out of bounds"), "{text}");
    let address = r.address(&text);
    assert!(address.len() <= 2000 && text.lines().count() > 20, "{} {}", address.len(), text.lines().count());
    assert!(address.starts_with("https://github.com/Dmytrokain/hovirka/issues/new?title=Crash%201.3.0%3A%20talk%2Fstore.rs%3A212&body="), "{address}");
    assert!(address.is_ascii() && !address.contains([' ', '"', '\n']));
    let bytes: Vec<u8> = address.split("&body=").nth(1).unwrap().split('%').enumerate().flat_map(|(i, p)| if i == 0 { p.as_bytes().to_vec() } else { [&[u8::from_str_radix(&p[..2], 16).unwrap()], &p.as_bytes()[2..]].concat() }).collect();
    assert!(String::from_utf8(bytes).unwrap().contains(&text));
}

// macOS has a window of its own.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_window_shows_the_report_before_it_goes_anywhere() {
    use super::screen::Screen;
    use crate::crash::{Crash, Ended};
    use crate::crash_window::CrashWindow;

    let open = |ended| {
        let r = report();
        let text = r.text("Windows 11 (26300)");
        CrashWindow::new(Crash { ended, address: r.address(&text), text })
    };
    let mut w = open(Ended::Talk);
    w.browse = |a| Err(a[..20].into());
    let mut s = Screen::new(560.0, 700.0);
    s.rest(&mut |ui| w.draw(ui));
    assert!(s.has("Hovirka stopped because of an error") && s.has("saved up to this moment") && s.has("Start again"));
    assert!(!s.has("index out of bounds") && !s.has("Copy the report"));
    s.click("Show the report", &mut |ui| w.draw(ui));
    assert!(s.has("index out of bounds: the len is 3") && s.has("aren’t in the report"));
    s.click("Copy the report", &mut |ui| w.draw(ui));
    assert_eq!(s.copied.as_deref(), Some(report().text("Windows 11 (26300)").as_str()));
    assert!(s.has("Copied"));
    s.click("Report on GitHub…", &mut |ui| w.draw(ui));
    assert!(s.has("https://github.com/D"));
    // After one of the windows there is nothing to start.
    let mut w = open(Ended::Window);
    s.rest(&mut |ui| w.draw(ui));
    assert!(s.has("A window closed because of an error") && s.has("Close") && !s.has("Start again"));
}
