use crate::recent::{MOST, Recent, pack, unpack};

#[ignore = "1.2"]
#[test]
fn keeps_the_latest() {
    let mut r = Recent::new();
    assert!(r.all().is_empty());
    for t in ["one", "", "two", "three", "four"] {
        r.add(t);
    }
    assert_eq!(MOST, 3);
    assert_eq!(r.all(), ["four", "three", "two"]);
    r.replace("FOUR");
    assert_eq!(r.all(), ["FOUR", "three", "two"]);
    let mut empty = Recent::new();
    empty.replace("only");
    assert_eq!(empty.all(), ["only"]);
}

#[ignore = "1.2"]
#[test]
fn reach_the_panel() {
    for texts in [vec![], vec!["Рядок\nі ще один\t\"так\" \\n".to_string()], vec!["a".into(), "b\u{1f}\u{1e}|;".into(), "c".into()]] {
        let packed = pack(&texts);
        // An environment can't have a zero in it.
        assert!(!packed.contains('\0'));
        assert_eq!(unpack(&packed).len(), texts.len());
    }
    let two = vec!["перший, з комою".to_string(), "другий\nрядок".into()];
    assert_eq!(unpack(&pack(&two)), two);
    // Windows takes 32767 characters. The newest text matters most, and none is cut.
    let long = |c: &str, n| c.repeat(n);
    let texts = vec![long("я", 9_000), long("b", 14_000), long("c", 14_000)];
    let packed = pack(&texts);
    assert!(packed.encode_utf16().count() <= 30_000);
    let back = unpack(&packed);
    assert_eq!(back[0], texts[0]);
    assert!(back.iter().all(|t| texts.contains(t)));
    assert!(unpack("").is_empty());
}
