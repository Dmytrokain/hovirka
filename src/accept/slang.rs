use crate::settings::Settings;
use crate::slang::{self, Chosen, Set};
use crate::text::{Typed, finish};
use crate::words::fix;

fn set(id: &str) -> &'static Set {
    Set::named(id).unwrap()
}

/// These choices for the Ukrainian IT set.
fn with(f: impl FnOnce(&mut Chosen, &Set)) -> Settings {
    let mut slang = Chosen::NONE;
    f(&mut slang, set("uk-it"));
    Settings { slang, words: Vec::new(), snippets: Vec::new(), rules: Vec::new(), cloud: false, commands: false, fillers: false, ..crate::settings::get() }
}

fn typed(s: &Settings, lang: &str, text: &str) -> String {
    match finish(text, lang, None, s) {
        Typed::Text(t) => t,
        other => panic!("{other:?}"),
    }
}

/// Nothing changes until the user switches a set on, and it only works in its own language.
#[test]
fn a_set_works_when_it_is_on_and_in_its_language() {
    let off = with(|_, _| ());
    assert!(slang::entries(&off, "uk").is_empty() && slang::hints(&off, "uk").is_empty());
    let on = with(|c, it| c.switch(it, true));
    assert_eq!(typed(&on, "uk", "Глянь пул реквест."), "Глянь пул-реквест.");
    assert!(slang::hints(&on, "uk").contains(&"пул-реквест"));
    assert!(slang::entries(&on, "en").is_empty() && slang::hints(&on, "en").is_empty());
}

#[test]
fn borrowed_words_can_be_written_in_latin_letters() {
    let s = with(|c, it| {
        c.switch(it, true);
        c.write_latin(it, true);
    });
    assert_eq!(typed(&s, "uk", "Пул-реквест готовий, глянь пул реквест."), "Pull request готовий, глянь pull request.");
    let shown = |c: &Chosen| set("uk-it").example(c).into_iter().map(|p| p.0).collect::<String>();
    assert!(shown(&s.slang).contains("pull request") && shown(&Chosen::NONE).contains("пул-реквест"));
}

/// A word of the slang that is also an ordinary one is left as it was heard.
#[test]
fn ordinary_words_are_not_replaced() {
    let s = with(|c, _| ["en-tech", "en-business", "en-internet"].map(|id| c.switch(set(id), true)).into_iter().collect());
    let said = "We want to buy in bulk, wait til Monday, and watch a series a week in discord.";
    assert_eq!(typed(&s, "en", said), said);
    assert_eq!(typed(&s, "en", "The ebitda and the soc 2 are on github."), "The EBITDA and the SOC 2 are on GitHub.");
    assert!(slang::hints(&s, "en").contains(&"buy-in"));
}

/// What the model really wrote when these were read aloud.
#[test]
fn what_was_misheard_is_repaired() {
    let s = with(|c, it| {
        c.switch(it, true);
        c.switch(set("uk-gaming"), true);
    });
    assert_eq!(typed(&s, "uk", "Після респавнну тімейти пішли у данш, зроби ребез."), "Після респавну тіммейти пішли у данж, зроби ребейз.");
}

/// Dictation stays as quick with every set on.
#[test]
fn all_sets_are_quick() {
    let s = with(|c, _| slang::SETS.iter().for_each(|set| { c.switch(set, true); c.write_latin(set, true) }));
    let text = "Глянь мій пул реквест, а потім задеплой це на стейджинг. ".repeat(20);
    let start = std::time::Instant::now();
    let entries = slang::entries(&s, "uk");
    for _ in 0..10 {
        assert!(fix(&text, &entries).contains("pull request"));
    }
    let each = start.elapsed() / 10;
    println!("{} entries, {each:?} each", entries.len());
    assert!(each.as_millis() < if cfg!(debug_assertions) { 2000 } else { 60 }, "{each:?}");
}

#[test]
fn a_word_can_be_left_out() {
    let s = with(|c, it| {
        c.switch(it, true);
        c.leave_out(it, "пул-реквест", true);
    });
    assert_eq!(typed(&s, "uk", "Глянь пул реквест."), "Глянь пул реквест.");
    assert!(!slang::hints(&s, "uk").contains(&"пул-реквест"));
    let mut back = s.slang.clone();
    assert_eq!(back.missing(set("uk-it")), 1);
    back.all_back(set("uk-it"));
    assert_eq!(back.missing(set("uk-it")), 0);
}

/// It works while the set is on, in the Ukrainian cases too.
#[test]
fn a_word_can_be_added_to_a_set() {
    let it = set("uk-it");
    let mut c = Chosen::NONE;
    for refused in ["", " = ", "кубер =", "= Kubernetes", "Пул-реквест"] {
        assert!(!c.add(it, refused), "{refused}");
    }
    assert!(c.add(it, " кубер =  Kubernetes ") && c.is_on(it));
    assert!(!c.add(it, "Кубер = K8s"));
    let s = with(|x, _| *x = c.clone());
    assert_eq!(typed(&s, "uk", "Кубер лежить, немає кубера."), "Kubernetes лежить, немає Kubernetes.");
    assert_eq!(slang::own_hints(&s, "uk"), ["кубер"]);
    c.switch(it, false);
    let s = with(|x, _| *x = c.clone());
    assert_eq!(typed(&s, "uk", "Кубер лежить."), "Кубер лежить.");
    assert_eq!(c.own(set("uk-gaming")).count(), 0);
    c.remove(it, "кубер = Kubernetes");
    assert_eq!(c.own(it).count(), 0);
}

/// "Your words" are for everything, so they win over a set, and what the user added to a set wins over what came with it.
#[test]
fn the_users_words_win() {
    let s = with(|c, it| {
        c.switch(it, true);
        c.write_latin(it, true);
        assert!(c.add(it, "пул-реквест = PR"));
    });
    assert_eq!(fix("пул-реквест", &slang::entries(&s, "uk")), "PR");
    let s = Settings { words: vec!["пул-реквест = MR".into()], ..s };
    assert_eq!(fix("пул-реквест", &slang::entries(&s, "uk")), "MR");
}

#[test]
fn the_choice_survives_saving() {
    let it = set("uk-it");
    let mut c = Chosen::NONE;
    c.switch(it, true);
    c.switch(set("en-tech"), true);
    c.write_latin(it, true);
    c.leave_out(it, "мердж", true);
    assert!(c.add(it, "а|б = c=d"));
    let mut again = Chosen::NONE;
    for line in c.save().lines() {
        let (name, value) = line.split_once('=').unwrap();
        assert!(again.read(name, value), "{line}");
    }
    // Adding switched it on last.
    assert!(again.is_on(it) && again.in_latin(it) && again.left_out(it, "мердж") && again.own(it).eq(["а|б = c=d"]));
    assert_eq!(again.save(), c.save());
    assert!(!again.read("word", "x"));
}

/// Spaces don't make another entry of the same one.
#[test]
fn an_entry_is_added_once() {
    let it = set("uk-it");
    let mut c = Chosen::NONE;
    assert!(c.add(it, " мій  проєкт = MyProject"));
    assert!(!c.add(it, "Мій проєкт=MyProject") && !c.add(it, "мій  проєкт = Other") && !c.add(it, "пул-реквест"));
    assert!(c.own(it).eq(["мій проєкт = MyProject"]));
}
