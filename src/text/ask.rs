//! Asking for a rewrite at the end of a dictation: "The report is late. Hovirka, make it friendlier."
//!
//! Sending a text nobody asked to send is worse than missing a request, so every doubt here means no request.

/// What a request can be made of in one language. A phrase is compared word by word, whatever the marks in it.
struct Asking {
    lang: &'static str,
    /// The app's name as it may be recognized, the likeliest first.
    names: &'static [&'static str],
    please: &'static [&'static str],
    /// Imperatives, to one person and to "you" politely.
    verbs: &'static [&'static str],
    /// How the text should be: enough of a request by itself.
    styles: &'static [&'static str],
    /// Whether the imperative can't be taken for another form of the verb, as "make" can in "does Hovirka make
    /// mistakes". Where it can, only a mark beside the name shows that the app is spoken to.
    distinct: bool,
}

const ASKING: &[Asking] = &[
    Asking {
        lang: "uk",
        names: &["Говірка", "Говірко", "Hovirka"],
        please: &["будь ласка"],
        verbs: &[
            "зроби", "зробіть", "перепиши", "перепишіть", "скороти", "скоротіть", "переклади", "перекладіть", "напиши",
            "напишіть", "виправ", "виправте", "перефразуй", "перефразуйте", "сформулюй", "сформулюйте",
        ],
        styles: &[
            "коротше", "коротко", "стисліше", "дружньо", "дружніше", "приязно", "приязніше", "офіційно", "офіційніше",
            "по діловому", "діловіше", "ввічливо", "ввічливіше", "простіше", "англійською", "українською", "у стилі",
            "в стилі", "у тоні", "в тоні",
        ],
        distinct: true,
    },
    Asking {
        lang: "en",
        names: &["Hovirka", "Hovirca"],
        please: &["please"],
        verbs: &["make", "rewrite", "rephrase", "shorten", "translate", "write", "fix"],
        styles: &[
            "shorter", "friendlier", "friendly", "more friendly", "formal", "formally", "more formal", "politer",
            "more polite", "simpler", "casual", "more casual", "in english", "in the style", "in a style",
        ],
        distinct: false,
    },
    Asking {
        lang: "ru",
        names: &["Говирка", "Говирко", "Ховирка", "Hovirka"],
        please: &["пожалуйста"],
        verbs: &[
            "сделай", "сделайте", "перепиши", "перепишите", "сократи", "сократите", "переведи", "переведите",
            "напиши", "напишите", "исправь", "исправьте", "перефразируй", "перефразируйте", "сформулируй",
            "сформулируйте",
        ],
        styles: &[
            "короче", "покороче", "дружелюбно", "дружелюбнее", "официально", "официальнее", "вежливо", "вежливее",
            "проще", "по английски", "на английском", "в стиле",
        ],
        distinct: true,
    },
    Asking {
        lang: "pl",
        names: &["Hovirka", "Howirka", "Chowirka"],
        please: &["proszę"],
        verbs: &[
            "zrób", "zróbcie", "przepisz", "przepiszcie", "skróć", "skróćcie", "przetłumacz", "przetłumaczcie",
            "napisz", "napiszcie", "popraw", "poprawcie", "sformułuj", "sformułujcie",
        ],
        styles: &["krócej", "przyjaźnie", "przyjaźniej", "oficjalnie", "formalnie", "uprzejmiej", "po angielsku", "w stylu"],
        distinct: true,
    },
    Asking {
        lang: "de",
        names: &["Hovirka", "Howirka"],
        please: &["bitte"],
        verbs: &[
            "mach", "mache", "machen sie", "schreib", "schreibe", "schreiben sie", "kürz", "kürze", "kürzen sie",
            "übersetz", "übersetze", "übersetzen sie", "formulier", "formuliere", "formulieren sie", "korrigier",
            "korrigiere", "korrigieren sie",
        ],
        styles: &["kürzer", "freundlicher", "förmlicher", "formeller", "höflicher", "einfacher", "auf englisch", "im stil"],
        distinct: true,
    },
    Asking {
        lang: "es",
        names: &["Hovirka", "Jovirka", "Hovirca"],
        please: &["por favor"],
        verbs: &[
            "haz", "hazlo", "hazla", "haga", "hágalo", "reescribe", "reescríbelo", "reescriba", "acorta", "acórtalo",
            "acorte", "traduce", "tradúcelo", "traduzca", "escribe", "escríbelo", "escriba", "corrige", "corríjalo",
        ],
        styles: &["más corto", "más breve", "más amable", "más amigable", "más formal", "en inglés", "al estilo", "en el estilo"],
        distinct: false,
    },
    Asking {
        lang: "fr",
        names: &["Hovirka", "Hovirca"],
        please: &["s'il te plaît", "s'il vous plaît"],
        verbs: &[
            "fais", "faites", "rends", "rendez", "réécris", "réécrivez", "reformule", "reformulez", "raccourcis",
            "raccourcissez", "traduis", "traduisez", "écris", "écrivez", "corrige", "corrigez",
        ],
        styles: &["plus court", "plus amical", "plus formel", "plus poli", "en anglais", "dans le style"],
        distinct: false,
    },
];

/// `lang` may have a variant, as "en-GB".
fn asking(lang: &str) -> Option<&'static Asking> {
    let first = lang.split('-').next().unwrap_or(lang);
    ASKING.iter().find(|a| a.lang == first)
}

/// How the app's name may be recognized in this language, for the recognizer to expect and for `split` to find.
#[allow(dead_code)]
pub fn names(lang: &str) -> &'static [&'static str] {
    asking(lang).map_or(&[], |a| a.names)
}

fn apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | 'ʼ')
}

/// The words of a text, in lower case, each with where it starts and ends.
fn words(text: &str) -> Vec<(usize, usize, String)> {
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    for (i, c) in text.char_indices() {
        if !c.is_alphanumeric() && !apostrophe(c) {
            continue;
        }
        if out.last().is_none_or(|w| w.1 != i) {
            out.push((i, i, String::new()));
        }
        let w = out.last_mut().unwrap();
        w.1 = i + c.len_utf8();
        if apostrophe(c) {
            w.2.push('\'');
        } else {
            w.2.extend(c.to_lowercase());
        }
    }
    out
}

/// How many of the first `words` say one of the `phrases`.
fn begins(words: &[(usize, usize, String)], phrases: &[&str]) -> Option<usize> {
    phrases.iter().find_map(|p| {
        let n = p.split(' ').count();
        (words.len() >= n && p.split(' ').zip(words).all(|(a, w)| a == w.2)).then_some(n)
    })
}

/// Marks that set words apart. Not the dash, which in some languages stands for "is".
fn mark(c: char) -> bool {
    matches!(c, '.' | ',' | '!' | '?' | ':' | ';' | '…')
}

/// Whether another sentence starts somewhere in the text.
fn goes_on(text: &str) -> bool {
    text.char_indices().any(|(i, c)| {
        let rest = &text[i + c.len_utf8()..];
        matches!(c, '.' | '!' | '?' | '…') && rest.starts_with(char::is_whitespace) && rest.chars().any(char::is_alphanumeric)
    })
}

/// The text before the request, and the request without the name. None if nothing is asked, or there is nothing to
/// rewrite. Only what this finds is ever sent anywhere, so when in doubt it's None.
pub fn split<'a>(text: &'a str, lang: &str) -> Option<(&'a str, &'a str)> {
    let a = asking(lang)?;
    let words = words(text);
    for (i, &(start, end, ref name)) in words.iter().enumerate() {
        if !a.names.iter().any(|n| n.to_lowercase() == *name) {
            continue;
        }
        let after = &words[i + 1..];
        let please = begins(after, a.please).unwrap_or(0);
        let asked = &after[please..];
        let before = text[..start].trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '¿' | '¡'));
        let marked = text[end..].trim_start().starts_with(mark);
        let found = if begins(asked, a.verbs).is_some() {
            a.distinct || marked || before.ends_with(mark)
        } else if let Some(n) = begins(asked, a.styles) {
            // "Говірка офіційно вийшла" tells about the app: without a mark, a style has to be all that's said.
            let alone = asked.len() == n || begins(&asked[n..], a.please) == Some(asked.len() - n);
            // And these are ways of saying "in short", not requests.
            let idiom = asked.get(n).is_some_and(|w| {
                matches!(w.2.as_str(), "кажучи" | "говоря")
                    || matches!(asked[0].2.as_str(), "коротше" | "короче") && text[asked[0].1..].starts_with(mark)
            });
            (marked || alone) && !idiom
        } else {
            false
        };
        if !found {
            continue;
        }
        let said = before.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '-' | '–' | '—' | '¿' | '¡'));
        let request = text[after[0].0..].trim_end_matches(|c: char| c.is_whitespace() || mark(c));
        if said.chars().any(char::is_alphanumeric) && !goes_on(request) {
            return Some((said, request));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn talk_that_looks_like_a_request() {
        for (t, lang) in [
            ("I wonder, does Hovirka make mistakes?", "en"),
            ("Послухай. Говірка офіційно вийшла вчора.", "uk"),
            ("Послухай. Говірка, коротше кажучи, оновилася.", "uk"),
            ("Послухай. Говірка, коротше, це гарна річ.", "uk"),
            ("Escucha. Me gusta cómo Hovirka escribe mis textos.", "es"),
        ] {
            assert_eq!(split(t, lang), None, "{t}");
        }
    }

    #[test]
    fn other_ways_to_ask() {
        assert!(split("Звіт завтра говірко коротше", "uk").is_some());
        assert!(split("À demain. Hovirka, s’il te plaît, rends-le plus court.", "fr").is_some());
        assert!(split("Bis morgen. Hovirka, machen Sie das bitte kürzer.", "de").is_some());
        assert!(split("The build is 3.5. Hovirka, please translate it into Ukrainian.", "en").is_some());
    }
}
