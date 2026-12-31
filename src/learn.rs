//! Learning from corrections: the user corrects the last text, and gets entries for their own words (see `words`).

/// A correction is of a word or a short phrase. More is rewriting.
const LONGEST: usize = 3;
/// Longer texts aren't compared: it takes a number for each pair of their words. Ten minutes of speech are still fine.
const MOST_PAIRS: usize = 6_000_000;

struct Word<'a> {
    /// Without the marks around it.
    text: &'a str,
    /// For comparing: the case doesn't matter.
    lower: String,
    /// The first of a sentence, which has a capital anyway.
    starts: bool,
    /// Marks before or after it, which a phrase can't reach across.
    opened: bool,
    closed: bool,
}

fn words(text: &str) -> Vec<Word<'_>> {
    const BEFORE: &[char] = &['"', '\'', '«', '»', '“', '”', '„', '‘', '’', '(', '[', '¿', '¡', '—', '–', '-'];
    const AFTER: &[char] = &['.', ',', '!', '?', '…', ';', ':', '"', '\'', '«', '»', '“', '”', '‘', '’', ')', ']', '—', '–', '-', '。', '！', '？', '、', '，'];
    let mut out: Vec<Word> = Vec::new();
    let mut starts = true;
    for line in text.lines() {
        for token in line.split_whitespace() {
            let rest = token.trim_start_matches(BEFORE);
            let text = rest.trim_end_matches(AFTER);
            let ends = token.trim_end_matches(['"', '»', '”', ')']).ends_with(['.', '!', '?', '…']);
            if text.is_empty() {
                // A dash or the like, on its own.
                if let Some(last) = out.last_mut() {
                    last.closed = true;
                }
                starts |= ends;
                continue;
            }
            out.push(Word { text, lower: text.to_lowercase(), starts, opened: rest.len() < token.len(), closed: text.len() < rest.len() });
            starts = ends;
        }
        starts = true;
    }
    out
}

fn same(a: &Word, b: &Word) -> bool {
    a.lower == b.lower
}

/// The words both texts have, in order, as their places in each (the longest common subsequence).
fn kept(a: &[Word], b: &[Word]) -> Vec<(usize, usize)> {
    let width = b.len() + 1;
    // How many there are from each pair of places on.
    let mut n = vec![0u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            n[i * width + j] = if same(&a[i], &b[j]) { n[(i + 1) * width + j + 1] + 1 } else { n[(i + 1) * width + j].max(n[i * width + j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, Vec::new());
    while i < a.len() && j < b.len() {
        if same(&a[i], &b[j]) {
            out.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if n[(i + 1) * width + j] >= n[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Whether the word has no capital but its first letter.
fn plain_after_first(word: &str) -> bool {
    !word.chars().skip(1).any(char::is_uppercase)
}

/// The words as one phrase, if nothing but spaces is between them.
fn phrase(words: &[Word]) -> Option<String> {
    let broken = words.windows(2).any(|w| w[0].closed || w[1].opened || w[1].starts);
    let text = words.iter().map(|w| w.text).collect::<Vec<_>>().join(" ");
    (!broken && !text.contains('=')).then_some(text)
}

/// Entries for the words that were corrected.
pub fn suggest(typed: &str, corrected: &str) -> Vec<String> {
    let (a, b) = (words(typed), words(corrected));
    if a.len() * b.len() > MOST_PAIRS {
        return Vec::new();
    }
    let mut kept = kept(&a, &b);
    let unchanged = kept.len();
    // Mostly other words: a new text, not a corrected one.
    if a.len() > LONGEST && unchanged * 2 < a.len() {
        return Vec::new();
    }
    kept.push((a.len(), b.len()));
    let mut out: Vec<String> = Vec::new();
    let (mut i, mut j) = (0, 0);
    for (k, (x, y)) in kept.into_iter().enumerate() {
        let (heard, written) = (&a[i..x], &b[j..y]);
        let (short, long) = (heard.len().min(written.len()), heard.len().max(written.len()));
        // With nothing left to go by, only one word may have become one or two, or the other way round.
        if short > 0 && long <= LONGEST && (unchanged > 0 || (short == 1 && long <= 2)) {
            if let (Some(mut h), Some(w)) = (phrase(heard), phrase(written)) {
                if heard[0].starts && plain_after_first(&h) {
                    h = h.to_lowercase();
                }
                out.push(format!("{h} = {w}"));
            }
        }
        // Only the capitals differ: the word itself is enough. The capital of a new sentence says nothing.
        if k < unchanged {
            let (old, new) = (a[x].text, &b[y]);
            let sentence = new.starts && plain_after_first(new.text);
            if old != new.text && new.text.chars().any(char::is_uppercase) && !sentence && !new.text.contains('=') {
                out.push(new.text.to_string());
            }
            (i, j) = (x + 1, y + 1);
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|e| seen.insert(e.clone()));
    out
}

/// Entries for the other Ukrainian cases of an entry such as "гітхаб = GitHub". Only for a name written in Latin
/// letters and heard as a word ending in a consonant: it takes the endings, and what is written stays the same.
pub fn forms(entry: &str) -> Vec<String> {
    let Some((heard, written)) = entry.split_once('=') else { return Vec::new() };
    let (heard, written) = (heard.trim(), written.trim());
    let cyrillic = |c: char| matches!(c, '\u{0400}'..='\u{04FF}');
    let latin = |c: char| c.is_ascii_alphabetic() || matches!(c, '\u{00C0}'..='\u{024F}');
    let only = |s: &str, ok: &dyn Fn(char) -> bool| s.chars().any(ok) && s.chars().all(|c| !c.is_alphabetic() || ok(c));
    if !only(heard, &cyrillic) || !only(written, &latin) {
        return Vec::new();
    }
    let endings: &[&str] = match heard.chars().next_back() {
        Some('ж' | 'ч' | 'ш' | 'щ' | 'ц') => &["а", "у", "ем", "еві", "і"],
        // Before "і" these would change.
        Some('г' | 'к' | 'х') => &["а", "у", "ом", "ові"],
        Some('б' | 'в' | 'ґ' | 'д' | 'з' | 'л' | 'м' | 'н' | 'п' | 'р' | 'с' | 'т' | 'ф') => &["а", "у", "ом", "ові", "і"],
        _ => return Vec::new(),
    };
    endings.iter().map(|end| format!("{heard}{end} = {written}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// It runs with every key pressed in the box for corrections, where anything can be pasted.
    #[test]
    fn long_texts_take_no_time_or_memory() {
        let long = "слово ".repeat(20_000);
        let started = std::time::Instant::now();
        assert!(suggest(&long, &format!("{long} ще")).is_empty());
        assert!(started.elapsed().as_secs() < 2);
        let said = "одне слово ".repeat(700);
        assert_eq!(suggest(&format!("{said}гітхаб"), &format!("{said}GitHub")), ["гітхаб = GitHub"]);
    }

    #[test]
    fn a_phrase_stays_within_marks_and_capitals_of_a_sentence_are_dropped() {
        assert_eq!(suggest("Гітхаб працює", "GitHub працює"), ["гітхаб = GitHub"]);
        assert_eq!(suggest("use the api now", "use the API now"), ["API"]);
        assert_eq!(suggest("so we went home", "so. We went home"), Vec::<String>::new());
        assert_eq!(suggest("one two, three four five", "one dos, tres four five"), Vec::<String>::new());
        assert_eq!(suggest("Рядок один\nгітхаб тут", "Рядок один\nGitHub тут"), ["гітхаб = GitHub"]);
    }
}
