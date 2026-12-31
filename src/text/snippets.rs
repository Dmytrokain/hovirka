//! Longer texts typed for a short phrase. An entry is "my signature = Best regards,\nOlena", with `\n` for a line break.

use crate::words;

/// An entry's phrase and its text, with real line breaks. None if it isn't one yet.
#[allow(dead_code)] // until the windows use it
pub fn pair(entry: &str) -> Option<(String, String)> {
    let (phrase, full) = entry.split_once('=')?;
    // Trimmed before the breaks are real, so that one at either end stays.
    let (phrase, full) = (phrase.trim(), full.trim().replace(r"\n", "\n"));
    (!phrase.is_empty() && !full.is_empty()).then(|| (phrase.to_string(), full))
}

/// The entry for a phrase and a text as the user typed them. None if they can't be one.
#[allow(dead_code)]
pub fn entry(phrase: &str, text: &str) -> Option<String> {
    let phrase = phrase.trim();
    // A text box on Windows can end lines with "\r\n" or a lone "\r".
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.trim().replace('\n', r"\n");
    // The first "=" ends the phrase, and an entry is one line of the settings.
    (!phrase.is_empty() && !phrase.contains(['=', '\n', '\r']) && !text.is_empty()).then(|| format!("{phrase} = {text}"))
}

/// The model's marks around a phrase, which don't count.
fn bare(s: &str) -> &str {
    s.trim_matches(|c: char| c != '\n' && (c.is_whitespace() || ".,!?…;:¿¡。！？、，".contains(c)))
}

pub fn expand(text: &str, entries: &[String]) -> String {
    let list: Vec<(String, String)> = entries.iter().filter_map(|e| pair(e)).collect();
    let said = bare(text).to_lowercase();
    if let Some((_, full)) = list.iter().rev().find(|(phrase, _)| !said.is_empty() && bare(phrase).to_lowercase() == said) {
        return full.clone();
    }
    // Within a sentence, phrases are found as the user's words are. A mark stands for each text meanwhile, so that no
    // text is searched or changed: its capital letter keeps `words::fix` from adding one.
    let marks: Vec<String> = list.iter().enumerate().map(|(i, (phrase, _))| format!("{phrase} = \u{E000}A{i}\u{E001}")).collect();
    let marked = words::fix(text, &marks);
    let mut parts = marked.split('\u{E000}');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let found = part.strip_prefix('A').and_then(|p| p.split_once('\u{E001}'));
        let Some((full, mut rest)) = found.and_then(|(i, rest)| Some((&list.get(i.parse::<usize>().ok()?)?.1, rest))) else {
            out.push_str(part);
            continue;
        };
        out.push_str(full);
        // "St." at the end of a sentence needs no second full stop.
        if full.ends_with('.') && !rest.starts_with("..") {
            rest = rest.strip_prefix('.').unwrap_or(rest);
        }
        out.push_str(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expanded(text: &str, entries: &str) -> String {
        expand(text, &words::lines(entries))
    }

    #[test]
    fn writes_the_text_as_it_is() {
        assert_eq!(expanded("Моя пошта тут", "моя пошта = me@example.com"), "me@example.com тут");
        assert_eq!(expanded("Send to my address.", "my address = 1 Main St."), "Send to 1 Main St.");
        assert_eq!(expanded("Sig. Bye", r"sig = \nA = B\n"), "\nA = B\n. Bye");
    }

    #[test]
    fn the_longest_and_newest_phrase_wins() {
        assert_eq!(expanded("my mail", "my mail = old\nMy Mail = new"), "new");
        assert_eq!(expanded("use my work mail now", "my = X\nmy work mail = Y"), "use Y now");
    }

    #[test]
    fn keeps_a_line_break_that_was_asked_for() {
        assert_eq!(expanded("Sig.\n", "sig = A"), "A.\n");
    }
}
