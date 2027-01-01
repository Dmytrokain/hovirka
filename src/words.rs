//! The user's own words: names and terms the model wouldn't know, or would spell its own way.
//!
//! An entry is a word or a short phrase, "GitHub", or how it sounds and how to write it, "гітхаб = GitHub".
//! They help twice: the model is told to expect them, and in its text they get exactly the user's spelling.

use crate::settings::one_line;

/// The entries of a text with one in each line.
pub fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()
}

/// A word as its entry, with how it sounds if that is given. None if nothing is left, or "=" would make another of it.
fn word_entry(word: &str, sounds: &str) -> Option<String> {
    let (word, sounds) = (one_line(word), one_line(sounds));
    if word.is_empty() || word.contains('=') || sounds.contains('=') {
        return None;
    }
    Some(if sounds.is_empty() { word } else { format!("{sounds} = {word}") })
}

/// Adds a word, and how it sounds if that is given. False if there is nothing to add, or it is there already.
pub fn add_word(words: &mut Vec<String>, word: &str, sounds: &str) -> bool {
    let Some(entry) = word_entry(word, sounds).filter(|e| !words.contains(e)) else { return false };
    words.push(entry);
    true
}

/// The word of an entry, and how it sounds.
pub fn word_parts(entry: &str) -> (String, Option<String>) {
    match entry.split_once('=').map(|(sounds, word)| (word.trim(), sounds.trim())) {
        Some((word, sounds)) if !word.is_empty() && !sounds.is_empty() => (word.into(), Some(sounds.into())),
        // One with a side missing is shown as it is, to be removed.
        _ => (entry.trim().into(), None),
    }
}

/// What an entry sounds like, and how it is written. None if a side is missing, as while it's being typed.
fn sides(entry: &str) -> Option<(&str, &str)> {
    let (heard, written) = entry.split_once('=').unwrap_or((entry, entry));
    Some((heard.trim(), written.trim())).filter(|(h, w)| !h.is_empty() && !w.is_empty())
}

/// What to tell the model to expect. The newest come first, because it only takes a limited number.
pub fn hints(entries: &[String]) -> Vec<&str> {
    entries.iter().rev().filter_map(|e| sides(e)).map(|(heard, _)| heard).collect()
}

/// Scripts written without spaces, where a word can't be told from its neighbors.
fn unspaced(c: char) -> bool {
    matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{2E80}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7AF}')
}

/// Whether two letters next to each other belong to one word.
fn joined(a: Option<char>, b: Option<char>) -> bool {
    let letter = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() && !unspaced(c));
    letter(a) && letter(b)
}

/// How many bytes of `text` say `word`, whatever the case.
fn starts_with(text: &str, word: &str) -> Option<usize> {
    let mut rest = text.chars();
    for w in word.chars() {
        let same = rest.next().is_some_and(|t| t == w || t.to_lowercase().eq(w.to_lowercase()));
        if !same {
            return None;
        }
    }
    Some(text.len() - rest.as_str().len())
}

/// Writes the entries' words the user's way.
pub fn fix(text: &str, entries: &[String]) -> String {
    let mut list: Vec<_> = entries.iter().filter_map(|e| sides(e)).collect();
    if list.is_empty() {
        return text.to_string();
    }
    // The longest first, so that "New York Times" wins over "New York". Of equal ones, the newest.
    list.reverse();
    list.sort_by_key(|(heard, _)| std::cmp::Reverse(heard.len()));
    let mut out = String::with_capacity(text.len());
    let mut before = None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // Within a word there is nothing to look for.
        let starts = !joined(before, Some(c));
        let found = list.iter().filter(|_| starts).find_map(|(heard, written)| {
            let n = starts_with(rest, heard)?;
            let whole = !joined(rest[..n].chars().next_back(), rest[n..].chars().next());
            whole.then_some((n, *written))
        });
        let n = match found {
            Some((n, written)) => {
                // A word without capitals of its own still gets one at the start of a sentence.
                if c.is_uppercase() && !written.chars().any(char::is_uppercase) {
                    let mut w = written.chars();
                    out.extend(w.next().into_iter().flat_map(char::to_uppercase));
                    out.push_str(w.as_str());
                } else {
                    out.push_str(written);
                }
                n
            }
            None => {
                out.push(c);
                c.len_utf8()
            }
        };
        before = rest[..n].chars().next_back();
        rest = &rest[n..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(text: &str, entries: &str) -> String {
        fix(text, &lines(entries))
    }

    #[test]
    fn writes_words_the_users_way() {
        assert_eq!(fixed("Я залив це на github, а потім на Github.", "GitHub"), "Я залив це на GitHub, а потім на GitHub.");
        assert_eq!(fixed("Відкрий гітхаб. Гітхаб працює", "гітхаб = GitHub"), "Відкрий GitHub. GitHub працює");
        assert_eq!(fixed("In new york times and new york", "New York\nNew York Times"), "In New York Times and New York");
    }

    #[test]
    fn leaves_other_words_alone() {
        assert_eq!(fixed("Pineapple, apples, apple", "Apple"), "Pineapple, apples, Apple");
        assert_eq!(fixed("Гітхабом", "гітхаб = GitHub"), "Гітхабом");
        for e in ["", "=", "a =", "= b", "  \n "] {
            assert_eq!(fixed("a = b İi ß", e), "a = b İi ß");
        }
    }

    #[test]
    fn keeps_capitals_at_the_start_of_a_sentence() {
        assert_eq!(fixed("Kubectl works. Use kubectl", "kubectl"), "Kubectl works. Use kubectl");
        assert_eq!(fixed("Пж зроби, пж", "пж = будь ласка"), "Будь ласка зроби, будь ласка");
    }

    #[test]
    fn works_without_spaces() {
        assert_eq!(fixed("私は東京都庁で働く", "東京都庁 = 都庁"), "私は都庁で働く");
    }

    #[test]
    fn hints_what_is_heard_newest_first() {
        assert_eq!(hints(&lines("Hovirka\nгітхаб = GitHub\n= x")), ["гітхаб", "Hovirka"]);
    }
}
