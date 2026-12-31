//! Spoken commands: "new line", "new paragraph", and "undo that".

use std::ops::Range;

/// What can be said in one language. A phrase that may well be meant literally doesn't belong here.
struct Phrases {
    lang: &'static str,
    line: &'static [&'static str],
    paragraph: &'static [&'static str],
    undo: &'static [&'static str],
}

const PHRASES: &[Phrases] = &[
    Phrases { lang: "uk", line: &["новий рядок", "з нового рядка"], paragraph: &["новий абзац", "з нового абзацу"], undo: &["скасуй", "скасувати", "скасуй це"] },
    Phrases { lang: "en", line: &["new line", "newline"], paragraph: &["new paragraph"], undo: &["undo that", "scratch that"] },
    Phrases { lang: "ru", line: &["новая строка", "с новой строки"], paragraph: &["новый абзац", "с нового абзаца"], undo: &["отмени", "отменить", "отмени это"] },
    Phrases { lang: "pl", line: &["nowa linia", "nowy wiersz", "od nowej linii"], paragraph: &["nowy akapit"], undo: &["cofnij", "cofnij to"] },
    Phrases { lang: "de", line: &["neue zeile"], paragraph: &["neuer absatz"], undo: &["rückgängig", "rückgängig machen", "mach das rückgängig"] },
    Phrases { lang: "es", line: &["nueva línea"], paragraph: &["nuevo párrafo"], undo: &["deshacer", "deshacer eso", "deshaz eso"] },
    Phrases { lang: "fr", line: &["nouvelle ligne", "à la ligne"], paragraph: &["nouveau paragraphe"], undo: &["annuler", "annule ça", "annuler ça"] },
];

/// `lang` may have a variant, as "zh-Hant".
fn phrases(lang: &str) -> Option<&'static Phrases> {
    let first = lang.split('-').next().unwrap_or(lang);
    PHRASES.iter().find(|p| p.lang == first)
}

/// The marks that end a phrase.
fn mark(c: char) -> bool {
    matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '…')
}

/// As the phrases above are written.
fn plain(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// The text cut into phrases, each with the marks and spaces after it.
fn pieces(text: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let (mut start, mut end) = (0, None);
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        // A mark inside a word or a number, as in "3.5", ends nothing.
        let ends = mark(c) && !chars.peek().is_some_and(|&(_, n)| n.is_alphanumeric()) || matches!(c, '¿' | '¡');
        if ends {
            end.get_or_insert(i);
        } else if let Some(e) = end {
            if !c.is_whitespace() {
                out.push((&text[start..e], &text[e..i]));
                (start, end) = (i, None);
            }
        }
    }
    let e = end.unwrap_or(text.len());
    out.push((&text[start..e], &text[e..]));
    out
}

fn capitalize(s: &str) -> String {
    let Some((i, c)) = s.char_indices().find(|(_, c)| c.is_alphanumeric()) else { return s.to_string() };
    format!("{}{}{}", &s[..i], c.to_uppercase(), &s[i + c.len_utf8()..])
}

/// The line break that a phrase asks for, if it is a command.
fn break_for(p: &Phrases, words: &str) -> Option<&'static str> {
    let said = plain(words);
    if p.line.contains(&said.as_str()) {
        Some("\n")
    } else if p.paragraph.contains(&said.as_str()) {
        Some("\n\n")
    } else {
        None
    }
}

/// Where the phrases that `apply` turns into line breaks are, in bytes.
pub fn breaks(text: &str, lang: &str) -> Vec<Range<usize>> {
    let Some(p) = phrases(lang) else { return Vec::new() };
    let mut at = 0;
    let mut out = Vec::new();
    for (words, after) in pieces(text) {
        if break_for(p, words).is_some() {
            let start = at + words.len() - words.trim_start().len();
            out.push(start..start + words.trim().len());
        }
        // The pieces are the whole text, one after another.
        at += words.len() + after.len();
    }
    out
}

/// Puts line breaks where the user said to.
pub fn apply(text: &str, lang: &str) -> String {
    let Some(p) = phrases(lang) else { return text.to_string() };
    let mut out = String::with_capacity(text.len());
    let mut broke = false;
    for (words, after) in pieces(text) {
        let Some(breaks) = break_for(p, words) else {
            if broke {
                out += &capitalize(words);
            } else {
                out += words;
            }
            out += after;
            broke = false;
            continue;
        };
        out.truncate(out.trim_end_matches([' ', ',', '¿', '¡']).len());
        out += breaks;
        // The marks after a command are its own, but these two open the next sentence.
        out += after.trim_start_matches(|c: char| mark(c) || c.is_whitespace());
        broke = true;
    }
    out
}

/// The single words that take back the last dictation, for the recognizer to expect. Longer phrases are heard well
/// enough, and expecting them made "undo that" into "I'll undo that".
pub fn undo_words(lang: &str) -> Vec<&'static str> {
    phrases(lang).into_iter().flat_map(|p| p.undo).copied().filter(|u| !u.contains(' ')).collect()
}

/// Whether the whole dictation says to take back the last one.
pub fn is_undo(text: &str, lang: &str) -> bool {
    let said = plain(text.trim_matches(|c: char| mark(c) || c.is_whitespace() || matches!(c, '¿' | '¡')));
    phrases(lang).is_some_and(|p| p.undo.contains(&said.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_single_words_are_expected() {
        assert_eq!(undo_words("uk"), ["скасуй", "скасувати"]);
        assert_eq!(undo_words("en").len() + undo_words("xx").len(), 0);
    }

    #[test]
    fn several_in_a_row() {
        assert_eq!(apply("Молоко, новий рядок, новий рядок, хліб", "uk"), "Молоко\n\nХліб");
        assert_eq!(apply("New line. New paragraph.", "en"), "\n\n\n");
        assert_eq!(apply("New line. 5 apples", "en-GB"), "\n5 apples");
    }

    #[test]
    fn keeps_other_marks() {
        assert_eq!(apply("List: new line, milk", "en"), "List:\nMilk");
        assert_eq!(apply("Really? New line. «yes»", "en"), "Really?\n«Yes»");
        assert_eq!(apply("Hola. Nueva línea. ¿qué tal?", "es"), "Hola.\n¿Qué tal?");
    }

    #[test]
    fn a_dot_inside_a_word_ends_nothing() {
        for t in ["Open it. New line.txt is there", "Version 3.5, new line3.", "\"New line.\""] {
            assert_eq!(apply(t, "en"), t);
        }
    }
}
