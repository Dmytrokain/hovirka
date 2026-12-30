use crate::text::fillers::remove;

#[test]
#[ignore = "1.1"]
fn leaves_out_hesitation() {
    assert_eq!(remove("Я, е-е, думаю, що так.", "uk"), "Я думаю, що так.");
    assert_eq!(remove("Ем, привіт.", "uk"), "Привіт.");
    assert_eq!(remove("Um, I think, uh, so.", "en"), "I think so.");
    assert_eq!(remove("Uhh. Let me see.", "en"), "Let me see.");
}

/// The same letters are a real word in another language, or part of one.
#[test]
#[ignore = "1.1"]
fn leaves_real_words_alone() {
    for (t, lang) in [
        ("Wir treffen uns um acht.", "de"),
        ("Er kommt um neun.", "de"),
        ("The umbrella is here.", "en"),
        ("Ну, добре, емоції вщухли.", "uk"),
        ("Um", "pt"),
        ("", "en"),
    ] {
        assert_eq!(remove(t, lang), t);
    }
    assert_eq!(remove("Um, wir treffen uns, äh, um acht.", "de"), "Um, wir treffen uns um acht.");
}

#[test]
#[ignore = "1.1"]
fn may_leave_nothing() {
    assert_eq!(remove("Um.", "en"), "");
}
