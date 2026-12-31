//! Asking for a rewrite at the end of a dictation: "The report is late. Hovirka, make it friendlier."
//!
//! Sending a text nobody asked to send is worse than missing a request, so every doubt here means no request.

use crate::settings::one_line;
use std::ops::Range;

use crate::settings::Settings;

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
            // "Зміни" alone also means "changes".
            "зміни тон", "зміни стиль", "змініть тон", "змініть стиль", "поміняй тон", "поміняй стиль", "поміняйте тон",
            "поміняйте стиль",
        ],
        styles: &[
            "коротше", "коротко", "стисліше", "дружньо", "дружніше", "приязно", "приязніше", "офіційно", "офіційніше",
            "по діловому", "діловіше", "ввічливо", "ввічливіше", "простіше", "англійською", "українською", "у стилі",
            "в стилі", "у тоні", "в тоні", "дружнім тоном", "приязним тоном", "офіційним тоном", "діловим тоном",
            "ввічливим тоном", "у дружньому тоні", "в дружньому тоні", "у дружньому стилі", "в дружньому стилі",
            "в офіційному тоні", "в офіційному стилі", "в діловому тоні", "в діловому стилі",
        ],
        distinct: true,
    },
    Asking {
        lang: "en",
        names: &["Hovirka", "Hovirca"],
        please: &["please"],
        verbs: &[
            "make", "rewrite", "rephrase", "shorten", "translate", "write", "fix", "change the tone", "change the style",
            "change tone", "change its tone", "change this tone",
        ],
        styles: &[
            "shorter", "friendlier", "friendly", "more friendly", "formal", "formally", "more formal", "politer",
            "more polite", "simpler", "casual", "more casual", "in english", "in the style", "in a style",
            "in a friendly tone", "in a friendlier tone", "in a formal tone", "in a more formal tone", "in a polite tone",
            "in a casual tone", "in a friendly style", "in a formal style", "in a casual style",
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
            "сформулируйте", "измени тон", "измени стиль", "измените тон", "измените стиль", "поменяй тон", "поменяй стиль",
            "поменяйте тон", "поменяйте стиль", "смени тон", "смени стиль", "смените тон", "смените стиль",
        ],
        styles: &[
            "короче", "покороче", "дружелюбно", "дружелюбнее", "официально", "официальнее", "вежливо", "вежливее",
            "проще", "по английски", "на английском", "в стиле", "дружелюбным тоном", "официальным тоном",
            "деловым тоном", "вежливым тоном", "в дружелюбном тоне", "в дружелюбном стиле", "в официальном тоне",
            "в официальном стиле", "в деловом стиле",
        ],
        distinct: true,
    },
    Asking {
        lang: "pl",
        names: &["Hovirka", "Howirka", "Chowirka"],
        please: &["proszę"],
        verbs: &[
            "zrób", "zróbcie", "przepisz", "przepiszcie", "skróć", "skróćcie", "przetłumacz", "przetłumaczcie",
            "napisz", "napiszcie", "popraw", "poprawcie", "sformułuj", "sformułujcie", "zmień ton", "zmień styl",
            "zmieńcie ton", "zmieńcie styl",
        ],
        styles: &[
            "krócej", "przyjaźnie", "przyjaźniej", "oficjalnie", "formalnie", "uprzejmiej", "po angielsku", "w stylu",
            "przyjaznym tonem", "oficjalnym tonem", "uprzejmym tonem", "w przyjaznym tonie", "w oficjalnym tonie",
            "w przyjaznym stylu", "w oficjalnym stylu",
        ],
        distinct: true,
    },
    Asking {
        lang: "de",
        names: &["Hovirka", "Howirka"],
        please: &["bitte"],
        verbs: &[
            "mach", "mache", "machen sie", "schreib", "schreibe", "schreiben sie", "kürz", "kürze", "kürzen sie",
            "übersetz", "übersetze", "übersetzen sie", "formulier", "formuliere", "formulieren sie", "korrigier",
            "korrigiere", "korrigieren sie", "änder den ton", "ändere den ton", "ändern sie den ton", "änder den stil",
            "ändere den stil", "ändern sie den stil",
        ],
        styles: &[
            "kürzer", "freundlicher", "förmlicher", "formeller", "höflicher", "einfacher", "auf englisch", "im stil",
            "in einem freundlichen ton", "in freundlichem ton", "im freundlichen ton", "in freundlichem stil",
            "in einem förmlichen ton", "in förmlichem ton",
        ],
        distinct: true,
    },
    Asking {
        lang: "es",
        names: &["Hovirka", "Jovirka", "Hovirca"],
        please: &["por favor"],
        verbs: &[
            "haz", "hazlo", "hazla", "haga", "hágalo", "reescribe", "reescríbelo", "reescriba", "acorta", "acórtalo",
            "acorte", "traduce", "tradúcelo", "traduzca", "escribe", "escríbelo", "escriba", "corrige", "corríjalo",
            "cambia el tono", "cambia el estilo", "cámbiale el tono", "cambie el tono", "cambie el estilo",
            "cámbiele el tono",
        ],
        styles: &[
            "más corto", "más breve", "más amable", "más amigable", "más formal", "en inglés", "al estilo", "en el estilo",
            "en tono amable", "en tono formal", "en un tono amable", "en un tono amistoso", "en un tono formal",
        ],
        distinct: false,
    },
    Asking {
        lang: "fr",
        names: &["Hovirka", "Hovirca"],
        please: &["s'il te plaît", "s'il vous plaît"],
        verbs: &[
            "fais", "faites", "rends", "rendez", "réécris", "réécrivez", "reformule", "reformulez", "raccourcis",
            "raccourcissez", "traduis", "traduisez", "écris", "écrivez", "corrige", "corrigez", "change le ton",
            "change le style", "changez le ton", "changez le style",
        ],
        styles: &[
            "plus court", "plus amical", "plus formel", "plus poli", "en anglais", "dans le style", "sur un ton amical",
            "sur un ton formel", "sur un ton poli", "d'un ton amical", "avec un ton amical", "dans un style formel",
        ],
        distinct: false,
    },
];

/// `lang` may have a variant, as "en-GB".
fn asking(lang: &str) -> Option<&'static Asking> {
    let first = lang.split('-').next().unwrap_or(lang);
    ASKING.iter().find(|a| a.lang == first)
}

/// How the app's name may be recognized in this language, for the recognizer to expect and for `split` to find.
pub fn names(lang: &str) -> &'static [&'static str] {
    asking(lang).map_or(&[], |a| a.names)
}

/// What the user calls the app, as it may be recognized in this language: for the recognizer and for `split`.
pub fn own_names(s: &Settings, lang: &str) -> Vec<String> {
    // What was heard belongs to the name, so without one it means nothing.
    if s.name.trim().is_empty() {
        return Vec::new();
    }
    fn first(lang: &str) -> &str {
        lang.trim().split('-').next().unwrap_or(lang)
    }
    let heard = s.heard.iter().filter_map(|h| h.split_once('=')).filter(|(l, _)| first(l) == first(lang));
    let mut out: Vec<String> = Vec::new();
    for name in std::iter::once(s.name.as_str()).chain(heard.map(|(_, n)| n)).map(str::trim) {
        // A shorter one is too easily said by chance.
        if name.chars().filter(|c| c.is_alphanumeric()).count() >= 3 && !out.iter().any(|o| o.to_lowercase() == name.to_lowercase()) {
            out.push(name.to_string());
        }
    }
    out
}

/// How many characters of a style's explanation are sent: someone may paste a whole page there.
const HOW_LONG: usize = 1000;

fn too_short(name: &str) -> bool {
    name.chars().filter(|c| c.is_alphanumeric()).count() < 3
}

/// What to tell the user about a style of their own as they set it up, if something is wrong with it.
pub fn style_error(name: &str, how: &str) -> Option<&'static str> {
    if too_short(name) {
        Some("Give the style a name of at least three letters or digits")
    } else if name.contains('=') {
        // It's what parts the name from the rest in the settings.
        Some("The name can't have \"=\" in it")
    } else if how.trim().is_empty() {
        Some("Say how to write in this style")
    } else if how.trim().chars().count() > HOW_LONG {
        Some("Make the explanation shorter, up to 1000 characters")
    } else {
        None
    }
}

/// A way of rewriting that the user has set up.
struct Style<'a> {
    name: &'a str,
    words: Vec<(usize, usize, String)>,
    how: &'a str,
}

/// The finished ones of `Settings::styles`. Of two with one name the newer counts.
fn styles(entries: &[String]) -> Vec<Style<'_>> {
    let mut out: Vec<Style> = Vec::new();
    for (name, how) in entries.iter().rev().filter_map(|e| e.split_once('=')) {
        let (name, how) = (name.trim(), how.trim());
        let words = words(name);
        if !too_short(name) && !how.is_empty() && !out.iter().any(|s| same(&s.words, &words)) {
            out.push(Style { name, words, how });
        }
    }
    out
}

fn same(a: &[(usize, usize, String)], b: &[(usize, usize, String)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.2 == b.2)
}

/// Whether `words` say the name and nothing more, but for a "please".
fn only(words: &[(usize, usize, String)], name: &[(usize, usize, String)], please: &[&str]) -> bool {
    words.get(..name.len()).is_some_and(|w| same(w, name))
        && (words.len() == name.len() || begins(&words[name.len()..], please) == Some(words.len() - name.len()))
}

/// What a style is tried on in the settings.
pub const EXAMPLE: &str = "Can’t make it tomorrow, let’s do Friday.";

/// The request to rewrite in this style alone, as asking for it aloud would make it.
pub fn in_style(name: &str, how: &str) -> String {
    let (name, how) = (one_line(name), one_line(how));
    explain(&name, &[format!("{name} = {how}")])
}

/// The request, with what the user means by each style of theirs that it names.
pub(super) fn explain(request: &str, entries: &[String]) -> String {
    let said = words(request);
    let styles = styles(entries);
    let named: Vec<(Range<usize>, &Style)> = styles
        .iter()
        .flat_map(|s| {
            let at = said.windows(s.words.len()).enumerate().filter(|(_, w)| same(w, &s.words));
            at.map(move |(i, _)| (i..i + s.words.len(), s))
        })
        .collect();
    // "customers" within "for customers" isn't meant.
    let within = |r: &Range<usize>| named.iter().any(|(o, _)| o.start <= r.start && r.end <= o.end && o.len() > r.len());
    let mut out = request.to_string();
    for s in &styles {
        if named.iter().any(|(r, n)| n.name == s.name && !within(r)) {
            let how: String = s.how.chars().take(HOW_LONG).collect();
            out += &format!("\n\"{}\" means: {how}", s.name);
        }
    }
    out
}

fn apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’' | 'ʼ')
}

/// The words of a text, in lower case, each with where it starts and ends.
pub(super) fn words(text: &str) -> Vec<(usize, usize, String)> {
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

/// How many of the first `words` say one of the `phrases`: the longest of those that fit.
fn begins(words: &[(usize, usize, String)], phrases: &[&str]) -> Option<usize> {
    let said = phrases.iter().filter_map(|p| {
        let n = p.split(' ').count();
        (words.len() >= n && p.split(' ').zip(words).all(|(a, w)| a == w.2)).then_some(n)
    });
    said.max()
}

/// Marks that set words apart. Not the dash, which in some languages stands for "is".
fn mark(c: char) -> bool {
    matches!(c, '.' | ',' | '!' | '?' | ':' | ';' | '…')
}

/// Where the last sentence that is followed by another one ends.
fn last_sentence_break(text: &str) -> Option<usize> {
    let last_word = text.rfind(char::is_alphanumeric)?;
    let ends = |&(i, c): &(usize, char)| matches!(c, '.' | '!' | '?' | '…') && text[i + c.len_utf8()..].starts_with(char::is_whitespace);
    text[..last_word].char_indices().rev().find(ends).map(|(i, _)| i)
}

/// Where a request and what it's about are in the text, in bytes.
pub(super) struct Found {
    /// The text before the request ends here.
    pub said: usize,
    /// The name starts here.
    pub name: usize,
    /// The request without the name.
    pub request: Range<usize>,
}

/// Finds the request at the end. None if nothing is asked, or there is nothing to rewrite. Only what this finds is ever
/// sent anywhere, so when in doubt it's None.
///
/// `own` are more names for the app, from `own_names`, and `entries` the user's styles.
pub(super) fn find(text: &str, lang: &str, own: &[String], entries: &[String]) -> Option<Found> {
    let a = asking(lang)?;
    let theirs = styles(entries);
    // Each name as its words, and whether it's the user's. The app's own go first, as their rules are looser.
    let built = a.names.iter().map(|n| (words(n), false));
    let names: Vec<_> = built.chain(own.iter().map(|n| (words(n), true))).filter(|n| !n.0.is_empty()).collect();
    let words = words(text);
    // Found once, or a long text with many names would take forever.
    let goes_on = last_sentence_break(text);
    for i in 0..words.len() {
        for (name, own) in &names {
            if !words[i..].get(..name.len()).is_some_and(|w| w.iter().zip(name).all(|(w, n)| w.2 == n.2)) {
                continue;
            }
            let (start, end) = (words[i].0, words[i + name.len() - 1].1);
            let after = &words[i + name.len()..];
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
                let filler = matches!(asked[0].2.as_str(), "коротше" | "короче") && text[asked[0].1..].starts_with(mark);
                let idiom = asked.get(n).is_some_and(|w| matches!(w.2.as_str(), "кажучи" | "говоря") || filler && !alone);
                (marked || alone) && !idiom
            } else {
                false
            };
            // A style's name may be any words, so by itself it asks only where the app is clearly spoken to: set
            // apart on both sides, with nothing else said.
            let found = found || marked && before.ends_with(mark) && theirs.iter().any(|s| only(asked, &s.words, a.please));
            // A name of the user's may well be a person's, who comes up in ordinary talk: it has to open a sentence or
            // a part of one.
            if !found || *own && !before.ends_with(mark) {
                continue;
            }
            let said = before.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '-' | '–' | '—' | '¿' | '¡'));
            let from = after[0].0;
            let request = text[from..].trim_end_matches(|c: char| c.is_whitespace() || mark(c));
            if said.chars().any(char::is_alphanumeric) && goes_on.is_none_or(|at| at < from) {
                return Some(Found { said: said.len(), name: start, request: from..from + request.len() });
            }
        }
    }
    None
}

/// The text before the request, and the request without the name. See `find`.
#[cfg(test)]
pub fn split<'a>(text: &'a str, lang: &str, own: &[String]) -> Option<(&'a str, &'a str)> {
    let f = find(text, lang, own, &[])?;
    Some((&text[..f.said], &text[f.request]))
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
            assert_eq!(split(t, lang, &[]), None, "{t}");
        }
    }

    #[test]
    fn please_after_a_style_is_no_idiom() {
        assert!(split("Звіт завтра. Говірка, коротше, будь ласка.", "uk", &[]).is_some());
        assert!(split("Отчёт завтра. Говирка, короче, пожалуйста.", "ru", &[]).is_some());
        assert_eq!(split("Отчёт завтра. Говирка, короче, это хорошая вещь.", "ru", &[]), None);
    }

    #[test]
    fn asking_to_change_the_tone() {
        for (t, lang) in [
            ("Звіт завтра. Говірка, зміни тон на дружній.", "uk"),
            ("Звіт завтра. Говірка, змініть стиль на діловий.", "uk"),
            ("Звіт завтра. Говірка, дружнім тоном.", "uk"),
            ("The report is late. Hovirka, change the tone to friendly.", "en"),
            ("The report is late. Hovirka, in a friendly tone.", "en"),
            ("The report is late Hovirka in a friendly tone", "en"),
            ("Отчёт завтра. Говирка, поменяйте тон на дружеский.", "ru"),
            ("Raport jutro. Hovirka, zmień ton na przyjazny.", "pl"),
            ("Der Bericht kommt morgen. Hovirka, ändern Sie den Ton.", "de"),
            ("El informe llega mañana. Hovirka, cambia el tono.", "es"),
            ("Le rapport arrive demain. Hovirka, changez le ton.", "fr"),
        ] {
            assert!(split(t, lang, &[]).is_some(), "{t}");
        }
        // "Зміни" are changes here, and "changes" is no imperative.
        assert_eq!(split("Мені подобається. Говірка, зміни в новій версії чудові.", "uk", &[]), None);
        assert_eq!(split("I like it. Hovirka changes the tone of my texts.", "en", &[]), None);
    }

    #[test]
    fn a_style_alone_asks_only_when_the_app_is_addressed() {
        let s = ["for customers = Politely.".to_string()];
        for t in [
            "This is Hovirka, for customers.",
            "The report is late. Hovirka for customers.",
            "The report is late Hovirka, for customers.",
            "The report is late. Hovirka, for customers it is free.",
            "The report is late. Hovirka, for our customers.",
        ] {
            assert!(find(t, "en", &[], &s).is_none(), "{t}");
        }
        assert!(find("The report is late. Hovirka, please, for customers.", "en", &[], &s).is_some());
    }

    #[test]
    fn explains_the_styles_that_are_named() {
        let s = ["customers = A.", "for customers = Old.", "For customers! = New.", "very simple = B."].map(String::from);
        assert_eq!(explain("make it for customers", &s), "make it for customers\n\"For customers!\" means: New.");
        let long = [format!("long = {}", "ї".repeat(5000))];
        assert_eq!(explain("long", &long).chars().filter(|&c| c == 'ї').count(), HOW_LONG);
    }

    #[test]
    fn what_is_wrong_with_a_style() {
        assert_eq!(style_error("для клієнтів", "Ввічливо."), None);
        for (name, how) in [("a!", "Loudly."), ("a = b c", "Loudly."), ("loud", "  "), ("loud", &"x".repeat(1001))] {
            assert!(style_error(name, how).is_some(), "{name}");
        }
    }

    #[test]
    fn other_ways_to_ask() {
        assert!(split("Звіт завтра говірко коротше", "uk", &[]).is_some());
        assert!(split("À demain. Hovirka, s’il te plaît, rends-le plus court.", "fr", &[]).is_some());
        assert!(split("Bis morgen. Hovirka, machen Sie das bitte kürzer.", "de", &[]).is_some());
        assert!(split("The build is 3.5. Hovirka, please translate it into Ukrainian.", "en", &[]).is_some());
    }
}
