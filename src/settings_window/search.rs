//! Finding a setting by a word: what there is to find. The box is above the menu, the results are drawn by `tabs::results`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::tr;

/// A setting that can be found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    /// As it's written in the window, in English: show it through `tr`.
    pub title: &'static str,
    /// The section it's in: see `Tab::named`.
    pub tab: &'static str,
}

/// An entry with what the window needs to know of it.
pub struct Item {
    pub entry: Entry,
    /// The heading it's under in its section, where that says more than the section's name.
    pub part: &'static str,
    /// The text in the section that stands for it, to be shown once found.
    pub(super) anchor: &'static str,
    /// Other words to find it by, in both languages and in small letters.
    words: &'static str,
}

const fn item(tab: &'static str, title: &'static str, part: &'static str, words: &'static str) -> Item {
    Item { entry: Entry { title, tab }, part, anchor: title, words }
}

impl Item {
    const fn at(mut self, anchor: &'static str) -> Item {
        self.anchor = anchor;
        self
    }
}

/// Every setting, in the order of the menu.
pub const ITEMS: &[Item] = &[
    item("languages", "Languages and their keys", "", "languages language key hotkey add мови мова клавіша клавіші гаряча додати"),
    item("languages", "Undo key", "", "undo take back скасування скасувати прибрати клавіша"),
    item("languages", "Languages you no longer use", "Storage", "storage delete download disk model мови місце диску видалити завантажене моделі"),
    item("dictation", "Microphone", "", "hear through input device dictation чути через мікрофон пристрій диктування").at("Hear through"),
    item("dictation", "Check: say something", "Microphone", "microphone check test level loud dictation перевірка мікрофона гучність чути диктування"),
    item("dictation", "Hands-free", "How to dictate", "hands free tap twice dictation без рук двічі диктування"),
    item("dictation", "Spoken commands", "How to dictate", "voice commands new line paragraph dictation голосові команди новий рядок абзац диктування"),
    item("dictation", "Leave out \"um\"", "How to dictate", "um filler hesitation dictation е-е паразити вагання диктування"),
    item("dictation", "Show live words while speaking", "How to dictate", "live words preview screen dictation наживо слова екран диктування"),
    item("dictation", "Start when you sign in", "Startup", "autostart startup login boot dictation автозапуск запуск вхід диктування"),
    item("dictation", "Say hello when it starts", "Presence", "greeting start card presence вітання запуск картка присутність диктування"),
    item("dictation", "Moving icon", "Presence", "animation tray presence анімація значок трей присутність диктування"),
    item("dictation", "Sounds of dictation", "Presence", "sound beep drops gentle wood presence звук краплі дерево присутність диктування"),
    item("dictation", "Milestones", "Presence", "words count card presence рахунок слів картка присутність диктування"),
    item("dictation", "Permissions", "", "permissions access allow дозволи доступ дозволити диктування"),
    item("talks", "Conversation language", "", "conversation call language record розмова розмови дзвінок мова запис"),
    item("talks", "Remind me to tell the others", "", "remind warn record conversation call нагадування попередити запис розмова розмови дзвінок"),
    item("talks", "Remove the echo", "", "echo headphones speakers conversation call відлуння ехо навушники колонки розмова дзвінок"),
    item("talks", "Keep the texts", "", "keep delete history texts conversation call зберігати видалити історія тексти розмова розмови дзвінок"),
    item("words", "Your words", "", "words dictionary vocabulary names terms слова словник імена терміни"),
    item("slang", "Slang", "", "slang sets it games youth internet military сленг набори іт ігри молодь інтернет військовий"),
    item("snippets", "Snippets", "", "snippets template phrase signature шаблони шаблон фраза підпис адреса"),
    item("apps", "App rules", "", "apps program full stop capital line програми програма правила крапка велика літера рядок"),
    item("ai", "Rewrite with AI", "Rewriting", "ai rewriting rewrite translate claude gpt summary tidy ші переписування переписати переклад підсумок впорядкувати").at("Rewriting"),
    item("ai", "API key", "Rewriting", "api key service server claude gpt openai anthropic ollama ключ сервіс сервер переписування"),
    item("ai", "Its name", "Rewriting", "name call wake hovirka jarvis ім'я назва звати переписування"),
    item("ai", "Your styles", "", "style styles ai rewriting стиль стилі переписування"),
    item("look", "Theme", "", "look theme colours night ember forest paper contrast вигляд тема кольори"),
    item("look", "Colour", "Words on screen", "look color accent вигляд колір"),
    item("look", "Size", "Words on screen", "look font text large small вигляд розмір шрифт великий"),
    item("look", "Lines", "Words on screen", "look rows вигляд рядки"),
    item("look", "Background", "Words on screen", "look solid soft box вигляд тло фон"),
    item("look", "Place", "Words on screen", "look position top bottom вигляд місце позиція внизу вгорі"),
    item("look", "Wave that moves with your voice", "Words on screen", "look wave animation вигляд хвиля анімація"),
    item("look", "Language and key beside it", "Words on screen", "look tags label вигляд мова клавіша позначки"),
    item("look", "Language of the windows", "Windows", "look interface ui english ukrainian вигляд мова інтерфейсу вікон українська англійська"),
    item("look", "Light or dark", "Windows", "look dark light mode theme вигляд темна темні світла світлі режим"),
    item("look", "Back to the original look", "", "look reset default вигляд скинути початковий"),
    item("help", "What Hovirka can do", "", "help features everything довідка допомога можливості"),
    item("help", "See it played, step by step", "Help", "help tour tutorial guide довідка тур навчання"),
    item("help", "What’s new", "Help", "help news version update довідка новини версія оновлення"),
    item("help", "Write to us: @jstginger on Telegram", "Help", "help contact support bug feedback telegram довідка зв'язок підтримка помилка відгук"),
];

/// In small letters, and with one kind of apostrophe.
fn plain(text: &str) -> String {
    text.to_lowercase().replace(['’', 'ʼ'], "'")
}

/// The settings with these words, in the language of the windows or in English. None for an empty search.
pub fn find(typed: &str) -> Vec<Entry> {
    static UKRAINIAN: LazyLock<HashMap<String, String>> = LazyLock::new(|| tr::entries().collect());
    let typed = plain(typed);
    let words: Vec<&str> = typed.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    let all_in = |text: &str| words.iter().all(|w| text.contains(w));
    // What has the words in its name comes first.
    let (mut named, mut others) = (Vec::new(), Vec::new());
    for item in ITEMS {
        // Windows has nothing to allow.
        if cfg!(windows) && item.entry.title == "Permissions" {
            continue;
        }
        let title = item.entry.title;
        let names = plain(&format!("{title} {}", UKRAINIAN.get(title).map_or("", |t| t)));
        if all_in(&names) {
            named.push(item.entry);
        } else if all_in(&format!("{names} {}", item.words)) {
            others.push(item.entry);
        }
    }
    named.extend(others);
    named
}
