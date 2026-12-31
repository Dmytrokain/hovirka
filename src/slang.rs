//! Ready sets of slang that the user can switch on: words for a job, games or friends, each set for one language.
//!
//! A set works like the user's own words (see `words`), only while its language is dictated. The user can leave words out,
//! and add some that belong to the set alone.

use std::sync::OnceLock;

use crate::settings::{Settings, one_line};
use crate::{learn, words};

pub struct Set {
    /// In the settings file, and the name of its file in `res/slang`.
    pub id: &'static str,
    pub lang: &'static str,
    pub name: &'static str,
    /// A sentence to show it with. Its slang is in asterisks.
    example: &'static str,
    file: &'static str,
}

macro_rules! set {
    ($id:literal, $lang:literal, $name:literal, $example:literal) => {
        Set { id: $id, lang: $lang, name: $name, example: $example, file: include_str!(concat!("../res/slang/", $id, ".tsv")) }
    };
}

/// Each example is a sentence in the set's own language.
pub const SETS: [Set; 8] = [
    set!("uk-it", "uk", "IT", "Глянь мій *пул-реквест*, я вже *задеплоїв* на *стейджинг*."),
    set!("uk-gaming", "uk", "Games", "Ще одна *катка*, бо нас *понерфили*, а *респавн* далеко."),
    set!("uk-youth", "uk", "Youth and internet", "Це такий *крінж*, але загальний *вайб* — *імба*."),
    set!("uk-military", "uk", "Military", "У *бліндажі* тихо, *ротація* зранку, *тепловізор* заряджений."),
    set!("en-tech", "en", "Tech",
        "Run *kubectl* again, then open a *PR* in the *repo*."), // not translated
    set!("en-gaming", "en", "Games",
        "They *nerfed* my main, so *GG*, no *respawn*."), // not translated
    set!("en-internet", "en", "Internet",
        "He has *rizz*, and that’s *lowkey* the whole *lore*."), // not translated
    set!("en-business", "en", "Business",
        "The *OKRs* look fine, but *EBITDA* and *ARR* are late."), // not translated
];

/// A word of a set: a line of its file, with tabs between the parts and "; " within them.
pub struct Word {
    pub word: &'static str,
    /// Its cases, tenses and the like.
    forms: Vec<&'static str>,
    /// How it's written in Latin letters, for who prefers that. Empty if nobody does.
    pub latin: &'static str,
    /// What the model writes instead of it, or of one of its forms: "тімейти = тіммейти".
    misheard: Vec<&'static str>,
    pub meaning: &'static str,
    /// Whether it means something else too, outside of the slang. Then the model is only told to expect it.
    ordinary: bool,
}

impl Word {
    /// As it's written, with or without Latin letters for borrowed words.
    pub fn shown(&self, latin: bool) -> &'static str {
        if latin && !self.latin.is_empty() { self.latin } else { self.word }
    }
}

impl Set {
    #[cfg(any(test, target_os = "macos"))]
    pub fn named(id: &str) -> Option<&'static Set> {
        SETS.iter().find(|s| s.id == id)
    }

    pub fn words(&self) -> &'static [Word] {
        static ALL: [OnceLock<Vec<Word>>; SETS.len()] = [const { OnceLock::new() }; SETS.len()];
        let i = SETS.iter().position(|s| s.id == self.id).unwrap();
        ALL[i].get_or_init(|| self.file.lines().filter_map(read).collect())
    }

    /// The example in parts, and which of them are slang, as this user would get it.
    pub fn example(&self, chosen: &Chosen) -> Vec<(String, bool)> {
        let latin = chosen.in_latin(self);
        let write = |part: &str| if latin { words::fix(part, &self.entries(chosen)) } else { part.to_string() };
        self.example.split('*').enumerate().map(|(i, part)| if i % 2 == 1 { (write(part), true) } else { (part.to_string(), false) }).collect()
    }

    /// The first word that can be written in Latin letters too, both ways. None if the set has none.
    pub fn both_ways(&self) -> Option<[&'static str; 2]> {
        self.words().iter().find(|w| !w.latin.is_empty()).map(|w| [w.word, w.latin])
    }

    /// Its words as entries for `words::fix`, without what the user left out. The user's own come last, where they win.
    fn entries(&self, chosen: &Chosen) -> Vec<String> {
        let latin = chosen.in_latin(self);
        let mut out = Vec::new();
        for w in self.words().iter().filter(|w| !w.ordinary && !chosen.left_out(self, w.word)) {
            let spoken = std::iter::once(w.word).chain(w.forms.iter().copied());
            if latin && !w.latin.is_empty() {
                out.extend(spoken.chain(w.misheard.iter().map(|m| wrong(m, w.word).0)).flat_map(said).map(|heard| format!("{heard} = {}", w.latin)));
            } else {
                for form in spoken {
                    // Words without capitals or a hyphen are right however they are heard.
                    if form.chars().any(char::is_uppercase) {
                        out.push(form.to_string());
                    }
                    if form.contains('-') {
                        out.extend(said(form).skip(1).map(|heard| format!("{heard} = {form}")));
                    }
                }
                out.extend(w.misheard.iter().map(|m| wrong(m, w.word)).map(|(heard, right)| format!("{heard} = {right}")));
            }
        }
        for own in chosen.own(self) {
            out.extend(self.cases(own));
            out.push(own.to_string());
        }
        out
    }

    /// The other cases of the user's own entry: a name in Latin letters takes the Ukrainian ones.
    pub fn cases(&self, own: &str) -> Vec<String> {
        if self.lang == "uk" { learn::forms(own) } else { Vec::new() }
    }

    /// A few of its words for the list of sets, the user's own first.
    pub fn few(&self, chosen: &Chosen) -> String {
        let own = chosen.own(self).rev().map(|e| e.rsplit('=').next().unwrap_or(e).trim());
        own.chain(self.words().iter().map(|w| w.word)).take(6).collect::<Vec<_>>().join(", ") + "…"
    }
}

/// The word as it may be heard: itself, then without its hyphen, or with the other apostrophe.
fn said(word: &str) -> impl Iterator<Item = String> {
    let other = |from: char, to: &str| word.contains(from).then(|| word.replace(from, to));
    std::iter::once(word.to_string()).chain(other('-', " ")).chain(other('-', "")).chain(other('\'', "’"))
}

/// What is heard instead of what.
fn wrong(misheard: &'static str, word: &'static str) -> (&'static str, &'static str) {
    misheard.split_once('=').map_or((misheard, word), |(heard, right)| (heard.trim(), right.trim()))
}

fn read(line: &'static str) -> Option<Word> {
    let list = |part: &'static str| part.split(';').map(str::trim).filter(|p| !p.is_empty()).collect();
    let mut parts = line.split('\t').map(str::trim);
    let mut next = || parts.next().unwrap_or("");
    let (word, forms, latin, misheard, meaning, ordinary) = (next(), next(), next(), next(), next(), !next().is_empty());
    (!word.is_empty()).then(|| Word { word, forms: list(forms), latin, misheard: list(misheard), meaning, ordinary })
}

/// What the user chose. Sets go by their ids; one that this version doesn't know is kept for another that does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chosen {
    on: Vec<String>,
    /// The sets whose borrowed words are written in Latin letters.
    latin: Vec<String>,
    /// Words left out, and ones added: the set and the word or entry.
    out: Vec<(String, String)>,
    own: Vec<(String, String)>,
}

fn flip(list: &mut Vec<String>, id: &str, on: bool) {
    list.retain(|i| i != id);
    if on {
        list.push(id.to_string());
    }
}

/// What an entry listens for, with single spaces, as it's kept.
fn heard(entry: &str) -> String {
    one_line(entry.split('=').next().unwrap_or("")).to_lowercase()
}

impl Chosen {
    pub const NONE: Chosen = Chosen { on: Vec::new(), latin: Vec::new(), out: Vec::new(), own: Vec::new() };

    pub fn is_on(&self, set: &Set) -> bool {
        self.on.iter().any(|id| id == set.id)
    }

    pub fn switch(&mut self, set: &Set, on: bool) {
        flip(&mut self.on, set.id, on);
    }

    pub fn in_latin(&self, set: &Set) -> bool {
        self.latin.iter().any(|id| id == set.id)
    }

    pub fn write_latin(&mut self, set: &Set, on: bool) {
        flip(&mut self.latin, set.id, on);
    }

    pub fn left_out(&self, set: &Set, word: &str) -> bool {
        self.out.iter().any(|(id, w)| id == set.id && w == word)
    }

    /// How many words of the set are left out.
    pub fn missing(&self, set: &Set) -> usize {
        set.words().iter().filter(|w| self.left_out(set, w.word)).count()
    }

    pub fn leave_out(&mut self, set: &Set, word: &str, out: bool) {
        self.out.retain(|(id, w)| id != set.id || w != word);
        if out {
            self.out.push((set.id.into(), word.into()));
        }
    }

    pub fn all_back(&mut self, set: &Set) {
        self.out.retain(|(id, _)| id != set.id);
    }

    /// The entries the user added to the set, the newest last.
    pub fn own<'a>(&'a self, set: &Set) -> impl DoubleEndedIterator<Item = &'a str> {
        let id = set.id;
        self.own.iter().filter(move |(i, _)| i == id).map(|(_, e)| e.as_str())
    }

    /// Whether this can be added: a word that isn't in the set yet, or how one sounds and how to write it.
    pub fn can_add(&self, set: &Set, typed: &str) -> bool {
        let new = heard(typed);
        let whole = typed.split_once('=').is_none_or(|(_, written)| !written.trim().is_empty());
        let there = |w: &Word| std::iter::once(&w.word).chain(&w.forms).any(|f| f.to_lowercase() == new);
        // With "=", also for a word of the set that the user writes another way.
        let known = !typed.contains('=') && set.words().iter().any(there);
        !new.is_empty() && whole && !known && !self.own(set).any(|e| heard(e) == new)
    }

    /// Adds the user's own entry, and switches the set on, so that it works at once. False if it can't be added.
    pub fn add(&mut self, set: &Set, typed: &str) -> bool {
        let can = self.can_add(set, typed);
        if can {
            self.own.push((set.id.into(), one_line(typed)));
            self.switch(set, true);
        }
        can
    }

    pub fn remove(&mut self, set: &Set, entry: &str) {
        self.own.retain(|(id, e)| id != set.id || e != entry);
    }

    /// For the settings file.
    pub fn save(&self) -> String {
        let mut out = String::new();
        for (name, list) in [("slang", &self.on), ("slang_latin", &self.latin)] {
            list.iter().for_each(|id| out += &format!("{name}={id}\n"));
        }
        for (name, list) in [("slang_without", &self.out), ("slang_word", &self.own)] {
            list.iter().for_each(|(id, e)| out += &format!("{name}={id}|{}\n", one_line(e)));
        }
        out
    }

    /// Takes a line of the settings file. False if it's about something else.
    pub fn read(&mut self, name: &str, value: &str) -> bool {
        let pair = || value.split_once('|').map(|(id, e)| (id.trim().to_string(), e.trim().to_string())).filter(|(id, e)| !id.is_empty() && !e.is_empty());
        match name {
            "slang" => flip(&mut self.on, value, true),
            "slang_latin" => flip(&mut self.latin, value, true),
            "slang_without" => self.out.extend(pair()),
            "slang_word" => self.own.extend(pair()),
            _ => return false,
        }
        true
    }
}

fn sets_on<'a>(s: &'a Settings, lang: &str) -> impl Iterator<Item = &'static Set> + use<'a> {
    let lang = lang.to_string();
    SETS.iter().filter(move |set| set.lang == lang && s.slang.is_on(set))
}

/// Everything to write the user's way in this language: the sets that are on, and then the user's own words, which win.
pub fn entries(s: &Settings, lang: &str) -> Vec<String> {
    sets_on(s, lang).flat_map(|set| set.entries(&s.slang)).chain(s.words.iter().cloned()).collect()
}

/// What the user added to the sets that are on, to tell the model to expect it.
pub fn own_hints(s: &Settings, lang: &str) -> Vec<String> {
    let own: Vec<String> = sets_on(s, lang).flat_map(|set| s.slang.own(set)).map(String::from).collect();
    words::hints(&own).into_iter().map(String::from).collect()
}

/// The words of the sets that are on. The model takes only so many, so each set gives its first ones first.
pub fn hints(s: &Settings, lang: &str) -> Vec<&'static str> {
    let sets: Vec<Vec<&'static str>> =
        sets_on(s, lang).map(|set| set.words().iter().map(|w| w.word).filter(|w| !s.slang.left_out(set, w)).collect()).collect();
    let longest = sets.iter().map(Vec::len).max().unwrap_or(0);
    (0..longest).flat_map(|i| sets.iter().filter_map(move |set| set.get(i).copied())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_can_be_read() {
        for set in &SETS {
            assert!((60..=80).contains(&set.words().len()), "{}", set.id);
            for line in set.file.lines() {
                assert_eq!(line.matches('\t').count(), 5, "{}: {line}", set.id);
            }
            let mut seen = std::collections::HashSet::new();
            for w in set.words() {
                assert!(!w.meaning.is_empty() && (w.latin.is_empty() || !w.ordinary), "{}", w.word);
                // Two entries for one word would fight.
                for heard in std::iter::once(w.word).chain(w.forms.iter().copied()).chain(w.misheard.iter().map(|m| wrong(m, w.word).0)) {
                    assert!(!heard.contains(['=', '|', '*']) && seen.insert(heard.to_lowercase()), "{}: {heard}", set.id);
                }
            }
            assert_eq!(set.example.matches('*').count() % 2, 0);
        }
    }
}
