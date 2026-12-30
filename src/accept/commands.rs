use crate::text::commands::{apply, is_undo};

#[test]
#[ignore = "1.1"]
fn breaks_lines() {
    assert_eq!(apply("Привіт. Новий рядок. Як справи?", "uk"), "Привіт.\nЯк справи?");
    assert_eq!(apply("First point. New line. Second point.", "en"), "First point.\nSecond point.");
    assert_eq!(apply("Перше. Новий абзац. Друге.", "uk"), "Перше.\n\nДруге.");
    assert_eq!(apply("One. New paragraph. Two.", "en"), "One.\n\nTwo.");
}

#[test]
#[ignore = "1.1"]
fn between_commas_too() {
    assert_eq!(apply("Hello, new line, how are you?", "en"), "Hello\nHow are you?");
    assert_eq!(apply("Молоко, новий рядок, хліб", "uk"), "Молоко\nХліб");
}

/// Only a phrase standing alone is a command.
#[test]
#[ignore = "1.1"]
fn leaves_ordinary_sentences_alone() {
    for (t, lang) in [
        ("We need a new line of products.", "en"),
        ("Додай новий рядок у таблицю.", "uk"),
        ("Привіт. Новий рядок. Як справи?", "en"),
        ("", "uk"),
    ] {
        assert_eq!(apply(t, lang), t);
    }
    // Nothing is lost at the edges either.
    assert_eq!(apply("Кінець. Новий рядок.", "uk"), "Кінець.\n");
}

#[test]
#[ignore = "1.1"]
fn undo_only_when_nothing_else_is_said() {
    for (t, lang) in [("Скасуй.", "uk"), ("скасувати", "uk"), ("Undo that.", "en"), ("Scratch that", "en")] {
        assert!(is_undo(t, lang), "{t}");
    }
    for (t, lang) in [("Скасуй зустріч.", "uk"), ("Undo that change.", "en"), ("", "en")] {
        assert!(!is_undo(t, lang), "{t}");
    }
}

#[test]
#[ignore = "1.1"]
fn knows_the_main_languages() {
    for (t, lang) in [("A. Новая строка. B", "ru"), ("A. Nowa linia. B", "pl"), ("A. Neue Zeile. B", "de"), ("A. Nueva línea. B", "es"), ("A. Nouvelle ligne. B", "fr")] {
        assert_eq!(apply(t, lang), "A.\nB", "{lang}");
    }
}
