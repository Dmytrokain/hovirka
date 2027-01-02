//! Which language a phrase is in: tinyasr's model for that, tinylid, among the languages the user has.

use std::io::Read;

use tinyasr::lid::{Mode, Model};

/// Small enough to be part of the program, like the one that finds speech. From tinyasr, at `langs::COMMIT`.
static TINYLID: &[u8] = include_bytes!("../../res/tinylid.bin.gz");

/// Less sure than this, the phrase counts as in the same language as the one before.
const SURE: f32 = 0.7;

pub struct Tongue(Model);

impl Tongue {
    pub fn new() -> Result<Tongue, String> {
        let mut file = Vec::new();
        flate2::read::GzDecoder::new(TINYLID).read_to_end(&mut file).map_err(|e| e.to_string())?;
        Ok(Tongue(Model::from_bytes(&file)?))
    }

    /// One of `langs`; None only if there are none. `before`: of the phrase before.
    pub fn choose(&self, sound: &[f32], langs: &[String], before: Option<&str>) -> Option<String> {
        if langs.len() < 2 {
            return langs.first().cloned();
        }
        let codes: Vec<&str> = langs.iter().map(String::as_str).collect();
        let heard = self.0.restrict(&self.0.predict(sound, Mode::Fast), &codes);
        pick(&self.0.top(&heard, self.0.languages().len()), langs, before)
    }
}

/// The language without its script or country: tinylid can't hear those.
fn plain(code: &str) -> &str {
    code.split(['-', '_']).next().unwrap_or(code)
}

/// `heard`: languages and their probabilities, the likeliest first.
fn pick(heard: &[(&str, f32)], langs: &[String], before: Option<&str>) -> Option<String> {
    let mut found: Vec<(&String, f32)> = Vec::new();
    for l in langs {
        let p = heard.iter().filter(|h| h.0.eq_ignore_ascii_case(l) || plain(h.0).eq_ignore_ascii_case(plain(l))).map(|h| h.1).sum();
        found.push((l, p));
    }
    let all: f32 = found.iter().map(|f| f.1).sum();
    // Of two that sound the same, the first, as the user put it first.
    let best = found.iter().rev().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let before = before.and_then(|b| langs.iter().find(|l| *l == b));
    Some(before.filter(|_| all <= 0.0 || best.1 / all < SURE).unwrap_or(best.0).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsure_means_the_same_as_before() {
        let langs = ["uk".to_string(), "en".to_string()];
        let pick = |heard: &[(&str, f32)], before| pick(heard, &langs, before).unwrap();
        assert_eq!(pick(&[("en", 0.9), ("uk", 0.1)], Some("uk")), "en");
        assert_eq!(pick(&[("en", 0.6), ("uk", 0.4)], Some("uk")), "uk");
        assert_eq!(pick(&[("en", 0.6), ("uk", 0.4)], None), "en");
        // What is left for languages nobody chose doesn't make it unsure.
        assert_eq!(pick(&[("other", 0.7), ("en", 0.28), ("uk", 0.02)], Some("uk")), "en");
        assert_eq!(pick(&[], Some("en")), "en");
        assert_eq!(pick(&[], None), "uk");
    }

    #[test]
    fn the_model_loads_and_knows_every_language_of_ours() {
        let t = Tongue::new().unwrap();
        let missing: Vec<&str> = crate::langs::all().iter().map(|l| l.0).filter(|c| !t.0.languages().iter().any(|l| plain(l).eq_ignore_ascii_case(plain(c)))).collect();
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(t.choose(&[0.0; 16000], &["uk".into()], None).as_deref(), Some("uk"));
        assert!(t.choose(&[0.0; 16000], &["uk".into(), "en".into()], None).is_some());
    }
}
