use crate::text::snippets::expand;

fn expanded(text: &str, entry: &str) -> String {
    expand(text, &[entry.to_string()])
}

/// The full stop is the model's, not the user's.
#[test]
#[ignore = "1.1"]
fn a_phrase_alone_becomes_the_text_exactly() {
    assert_eq!(expanded("Мій підпис.", r"мій підпис = З повагою,\nОлена"), "З повагою,\nОлена");
    assert_eq!(expanded("my address", "my address = 1 Main St."), "1 Main St.");
}

#[test]
#[ignore = "1.1"]
fn also_within_a_sentence() {
    assert_eq!(expanded("Пиши на мою пошту, будь ласка.", "мою пошту = me@example.com"), "Пиши на me@example.com, будь ласка.");
}

#[test]
#[ignore = "1.1"]
fn leaves_the_rest_alone() {
    assert_eq!(expanded("Підписка діє.", "підпис = X"), "Підписка діє.");
    // The text of one entry isn't searched for others.
    assert_eq!(expand("a", &["a = b".into(), "b = c".into()]), "b");
    for broken in ["", "=", "a =", "= b"] {
        assert_eq!(expanded("a b", broken), "a b");
    }
}
