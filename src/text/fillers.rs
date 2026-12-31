//! Leaves out sounds of hesitation, such as "um".

/// The sounds that are no words in this language, with each letter once: "еее" is "е" here.
fn sounds(lang: &str) -> &'static [&'static str] {
    match lang.split('-').next().unwrap_or(lang) {
        "uk" => &["е", "ем"],
        "ru" => &["э", "эм"],
        "en" => &["um", "uh", "uhm", "erm"],
        "pl" => &["y", "e", "ym"],
        "de" => &["äh", "ähm", "öhm"],
        "es" => &["em", "ehm"],
        "fr" => &["euh", "heu"],
        _ => &[],
    }
}

fn is_sound(word: &str, sounds: &[&str]) -> bool {
    let mut letters: Vec<char> = word.split('-').flat_map(str::chars).collect();
    // One letter alone may be its name, and all capitals an abbreviation such as "ER".
    if letters.len() < 2 || letters.iter().all(|c| c.is_uppercase()) || word.starts_with('-') || word.ends_with('-') {
        return false;
    }
    letters = letters.into_iter().flat_map(char::to_lowercase).collect();
    letters.dedup();
    sounds.contains(&letters.into_iter().collect::<String>().as_str())
}

fn ends_sentence(word: &str) -> bool {
    word.ends_with(['.', '!', '?', '…'])
}

pub fn remove(text: &str, lang: &str) -> String {
    let sounds = sounds(lang);
    let mut out: Vec<String> = Vec::new();
    // What a removed sound leaves for the next word.
    let (mut opening, mut capital, mut found) = (String::new(), false, false);
    for word in text.split_whitespace() {
        let body = word.trim_start_matches(['¿', '¡']);
        let core = body.trim_end_matches(['.', ',', '!', '?', '…', ';', ':']);
        if !is_sound(core, sounds) {
            let mut w = std::mem::take(&mut opening);
            let mut chars = word.chars();
            match chars.next() {
                Some(c) if capital => {
                    w.extend(c.to_uppercase());
                    w.push_str(chars.as_str());
                }
                _ => w.push_str(word),
            }
            capital = false;
            out.push(w);
            continue;
        }
        found = true;
        opening.push_str(&word[..word.len() - body.len()]);
        let starts = out.last().is_none_or(|w| ends_sentence(w));
        capital |= starts && core.starts_with(char::is_uppercase);
        let after = &body[core.len()..];
        if let Some(last) = out.last_mut() {
            last.truncate(last.trim_end_matches(',').len());
            // The mark that ended the sentence stays with what is left of it.
            let after = after.trim_start_matches(',');
            if !last.ends_with(['.', '!', '?', '…', ';', ':']) {
                last.push_str(after);
            }
        }
    }
    if found { out.join(" ") } else { text.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_end_of_the_sentence() {
        assert_eq!(remove("Well, um. Yes, uh?", "en"), "Well. Yes?");
        assert_eq!(remove("Done. Um, erm, next", "en-US"), "Done. Next");
    }

    #[test]
    fn leaves_what_only_looks_like_a_sound() {
        for (t, lang) in [("To err is human, uh-huh.", "en"), ("Go to the ER.", "en"), ("Літера е і 5 мм.", "uk"), ("Padres e hijos, ¿eh?", "es"), ("The word \"um\".", "en")] {
            assert_eq!(remove(t, lang), t);
        }
    }

    #[test]
    fn stretched_sounds() {
        assert_eq!(remove("Ееее, так, е-е-ем, ні", "uk"), "Так ні");
        assert_eq!(remove("¿Ehm, qué?", "es"), "¿Qué?");
    }
}
