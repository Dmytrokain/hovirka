use crate::hear::{name, remember};

#[test]
#[ignore = "1.1"]
fn takes_the_name_from_what_was_said() {
    assert_eq!(name("Джарвіс."), Some("Джарвіс".into()));
    assert_eq!(name("  Hey, Jarvis! "), Some("Hey Jarvis".into()));
    // Noise, too short to be safe, or a whole sentence.
    for t in ["", " … ", "Ma.", "Я не знаю, що тут казати."] {
        assert_eq!(name(t), None, "{t}");
    }
}

#[test]
#[ignore = "1.1"]
fn keeps_one_for_each_language() {
    let mut heard = vec!["en=Jarvis".to_string(), "uk=Джарвіз".into()];
    remember(&mut heard, "uk", "Джарвіс");
    remember(&mut heard, "pl", "Dżarwis");
    heard.sort();
    assert_eq!(heard, ["en=Jarvis", "pl=Dżarwis", "uk=Джарвіс"]);
}
