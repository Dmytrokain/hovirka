//! Every language tinyasr can recognize, and the model file each one needs.

pub struct Model {
    /// File name in tinyasr's `models` folder, without `.tzf.gz`.
    pub name: &'static str,
    /// Size and SHA-256 of the `.tzf.gz` download.
    pub bytes: u64,
    pub sha256: &'static str,
    /// tinyasr's language codes, and their names.
    pub langs: &'static [(&'static str, &'static str)],
}

/// The tinyasr commit the models are from; the same one as `vendor/tinyasr`. `packaging/models.sh` reads it, and the
/// names and checksums below.
#[allow(dead_code)]
pub const COMMIT: &str = "c2e03f2";

/// If a language is in several models, the first one is preferred. Left out: en-fa (Persian has its own, better model),
/// and languages that a model only has as a side effect, such as English in the Uzbek one.
pub const MODELS: &[Model] = &[
    Model {
        name: "en-ru-uk",
        bytes: 33400935,
        sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
        langs: &[("en", "English"), ("ru", "Russian"), ("uk", "Ukrainian")],
    },
    Model {
        name: "en-es-it-pt",
        bytes: 32201841,
        sha256: "7f2dcfcf16abd076769291aff538afa48ae08697c1ec69b90c7b9896f28b2e20",
        langs: &[("en", "English"), ("es", "Spanish"), ("it", "Italian"), ("pt", "Portuguese")],
    },
    Model {
        name: "am",
        bytes: 36730123,
        sha256: "51a75b6df8bdc1b1d220015c5a9849499dfe63b8e1c59b7e9d4fa5777f6bb827",
        langs: &[("am", "Amharic")],
    },
    Model {
        name: "ar",
        bytes: 31288207,
        sha256: "5fe1ead077de58c3ad899b9ca8f25bf64797872ca8f8a380d41a8ed927e8cbb4",
        langs: &[("ar", "Arabic"), ("ar-EG", "Arabic (Egypt)"), ("ar-Levantine", "Arabic (Levant)"), ("ar-Gulf", "Arabic (Gulf)"), ("ar-IQ", "Arabic (Iraq)"), ("ar-MA", "Arabic (Morocco)"), ("ar-DZ", "Arabic (Algeria)"), ("ar-TN", "Arabic (Tunisia)"), ("ar-LY", "Arabic (Libya)"), ("ar-SD", "Arabic (Sudan)"), ("ar-YE", "Arabic (Yemen)"), ("ar-MR", "Arabic (Mauritania)")],
    },
    Model {
        name: "be",
        bytes: 36771925,
        sha256: "550c75a2e67f7d9a8f9a294a30d174ea3d4e6823035ce7905581f034c406f744",
        langs: &[("be", "Belarusian")],
    },
    Model {
        name: "bg-sr-hr-bs-sl-mk",
        bytes: 36792926,
        sha256: "633afa5ce0d5f8395bf340c40d74135e8c688e9039d7a29b2f3793ceb1fe55a9",
        langs: &[("bg", "Bulgarian"), ("sr", "Serbian (Cyrillic)"), ("sr_latn", "Serbian (Latin)"), ("hr", "Croatian"), ("bs", "Bosnian"), ("sl", "Slovenian"), ("mk", "Macedonian")],
    },
    Model {
        name: "bn",
        bytes: 35834382,
        sha256: "acf676cdf33b97072f83224a5af7af105f1a4d86d7e448b6a4afc5d387cba791",
        langs: &[("bn", "Bengali")],
    },
    Model {
        name: "el",
        bytes: 35845004,
        sha256: "d3f8672c1908d2bcc34c92ee33b32ea89deea0c0e94559b923d5b4a7f3cc2361",
        langs: &[("el", "Greek")],
    },
    Model {
        name: "en-km",
        bytes: 30127841,
        sha256: "3c967ecf85208ef859f8610084df306b844f01a82f072aeda1413f960774d590",
        langs: &[("km", "Khmer")],
    },
    Model {
        name: "fa",
        bytes: 35815700,
        sha256: "aaec798b1752cac92070a21f76ade1eb5773d118990345006f92891978a81514",
        langs: &[("fa", "Persian")],
    },
    Model {
        name: "fr-de",
        bytes: 32274593,
        sha256: "bad824503ae2250abab9004e36e863746e540209e01200a2294314e185a6b226",
        langs: &[("fr", "French"), ("de", "German")],
    },
    Model {
        name: "gu-bn-pa-si-or-as",
        bytes: 38290793,
        sha256: "5199fb8981ed019731d7baa1b078043607814b9c10ee76f0ef741a4583d9c83d",
        langs: &[("gu", "Gujarati"), ("pa", "Punjabi"), ("si", "Sinhala"), ("or", "Odia"), ("as", "Assamese")],
    },
    Model {
        name: "he",
        bytes: 37799563,
        sha256: "dcda824d137c690816796803af6dfccaab82beb3a1d9387e446803b12aa2d365",
        langs: &[("he", "Hebrew")],
    },
    Model {
        name: "hi-mr-ur",
        bytes: 31845599,
        sha256: "5f537351717b1770462a9d5b5c073e02a8f861b7610afcf517f7b7127cff3840",
        langs: &[("hi", "Hindi"), ("hi-Deva", "Hindi (Devanagari only)"), ("mr", "Marathi"), ("mr-Deva", "Marathi (Devanagari only)"), ("ur", "Urdu")],
    },
    Model {
        name: "hu-fi-et",
        bytes: 37774766,
        sha256: "1a9748a89206e1dd0d34111d36e9c26e6ce81118da9258287601adcaaebca353",
        langs: &[("hu", "Hungarian"), ("fi", "Finnish"), ("et", "Estonian")],
    },
    Model {
        name: "id-ms",
        bytes: 31307751,
        sha256: "6182c427226c7ac59e92690fb86cde8414eba8ecb41af1d048bfb19d0e552756",
        langs: &[("id", "Indonesian"), ("ms", "Malay")],
    },
    Model {
        name: "ja",
        bytes: 38764152,
        sha256: "a45ae9ceefd835f445129186d305162ee40a2c7603b2c8bd762e4a51cbb303d7",
        langs: &[("ja", "Japanese"), ("ja-Hira", "Japanese (Hiragana)"), ("ja-Kana", "Japanese (Katakana)")],
    },
    Model {
        name: "ka-hy",
        bytes: 36813389,
        sha256: "28977ea8f4dae34968e1bc8f717dc8c34773fdbad97e5991c4fa369e22e5d73b",
        langs: &[("ka", "Georgian"), ("hy", "Armenian")],
    },
    Model {
        name: "kk-ky",
        bytes: 37766871,
        sha256: "8cebf29c2f128fbbeed46a93681f47303dc80d0418a723671ba56fe2c2da1f06",
        langs: &[("kk", "Kazakh"), ("ky", "Kyrgyz")],
    },
    Model {
        name: "ko",
        bytes: 37771646,
        sha256: "90628502ceb88b0d06f7d47a0d01f2a2c5be7ff5df940050c8a58837396a24f0",
        langs: &[("ko", "Korean")],
    },
    Model {
        name: "ku",
        bytes: 36787172,
        sha256: "9036cad19914bbdef6e57e75632c397bfea8a38fa2c247ac07098deb73e4b04a",
        langs: &[("ku-Kurmanji", "Kurdish (Kurmanji)"), ("ku-Sorani", "Kurdish (Sorani)")],
    },
    Model {
        name: "lt-lv",
        bytes: 36807639,
        sha256: "908d833e27a77289c20ff114b9567e45836d33eb7b79af037df649906b7d6991",
        langs: &[("lt", "Lithuanian"), ("lv", "Latvian")],
    },
    Model {
        name: "mn",
        bytes: 36715471,
        sha256: "4ad0c074a4996f2e7de27a96504b5967fb53dc218b1c701c7c7b34d87f50f295",
        langs: &[("mn", "Mongolian")],
    },
    Model {
        name: "my",
        bytes: 35838550,
        sha256: "d0deec7b8c745e5f66424c3b98e745d300b0c5f881372a040216dfcbdffda7ce",
        langs: &[("my", "Burmese")],
    },
    Model {
        name: "nl-sv-no-da-is-af",
        bytes: 38278216,
        sha256: "f3953e13b986071c11fc333ae6d9ca973fc0a67e9364fb5203e4ac7082e8d234",
        langs: &[("nl", "Dutch"), ("sv", "Swedish"), ("no-Bokmål", "Norwegian (Bokmål)"), ("no-Nynorsk", "Norwegian (Nynorsk)"), ("da", "Danish"), ("is", "Icelandic"), ("af", "Afrikaans")],
    },
    Model {
        name: "pl-cs-sk",
        bytes: 31813790,
        sha256: "571550b959e5214de3d8426db75cf108eda63bb532795200c32f0838fbb91849",
        langs: &[("pl", "Polish"), ("cs", "Czech"), ("sk", "Slovak")],
    },
    Model {
        name: "ro-sq",
        bytes: 36809390,
        sha256: "3ded1e7a2330cf38ebabbf1521d90f91ab6f3c32fbf01be009910fc190546d91",
        langs: &[("ro", "Romanian"), ("sq", "Albanian")],
    },
    Model {
        name: "ta-te-kn-ml",
        bytes: 38749394,
        sha256: "650a602c38c3472f0edc7aed79419fa059dc1b8887dc2e49e2333503add04853",
        langs: &[("ta", "Tamil"), ("te", "Telugu"), ("kn", "Kannada"), ("ml", "Malayalam")],
    },
    Model {
        name: "tg",
        bytes: 36742404,
        sha256: "33eaf337b15c98673606e8865be06aa5847c329aed16fd623ac80cdf46592785",
        langs: &[("tg", "Tajik")],
    },
    Model {
        name: "th-lo",
        bytes: 36804890,
        sha256: "eb8454822468b5d6b84846cd51ad92b1714278d435cefb818f8b43de68916e5c",
        langs: &[("th", "Thai"), ("lo", "Lao")],
    },
    Model {
        name: "tk",
        bytes: 36778359,
        sha256: "17c8a03f92f6a80f3d20536fea81b685b8fe801f7b2226c767cf0f27fb27c967",
        langs: &[("tk", "Turkmen")],
    },
    Model {
        name: "tr-az",
        bytes: 31313514,
        sha256: "84120b4649fa4d0d44888ef149d03cac9e4cdfd895d3dd17739f07cc63c85f67",
        langs: &[("tr", "Turkish"), ("az", "Azerbaijani")],
    },
    Model {
        name: "tt-ba",
        bytes: 37754690,
        sha256: "ef115fb5378a2dfed47504c39383fb64a57561fdc417044e1732a2959b7feb7c",
        langs: &[("tt", "Tatar"), ("ba", "Bashkir")],
    },
    Model {
        name: "uz",
        bytes: 34192850,
        sha256: "525696fb30a35ca5adb5615faec55553f451b9c2aa5401b33fa15bec2ae833b6",
        langs: &[("uz-Latn", "Uzbek (Latin)"), ("uz-Cyrl", "Uzbek (Cyrillic)"), ("uz-Latin-Russian", "Uzbek (mixed with Russian)")],
    },
    Model {
        name: "vi",
        bytes: 36794081,
        sha256: "3181dd5e2382c447fb09e204b90dd43f5cf93d44dab32ee20bb2b162cee139bb",
        langs: &[("vi", "Vietnamese")],
    },
    Model {
        name: "yue",
        bytes: 39728127,
        sha256: "8e7cce5aed5c546930259bb7f0eb5073b72194c2a403775b5b30e00c32fec29e",
        langs: &[("yue", "Cantonese")],
    },
    Model {
        name: "zh",
        bytes: 37248441,
        sha256: "5c381dab6ed388ac485c957835e3fe0d67edaebf00c98163b0666dabab478eea",
        langs: &[("zh-Hans", "Chinese (Simplified)"), ("zh-Hant", "Chinese (Traditional)")],
    },
];

/// All languages, by name: code and name.
pub fn all() -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<_> = MODELS.iter().flat_map(|m| m.langs).copied().collect();
    v.sort_by_key(|l| l.1);
    v.dedup();
    v
}

pub fn name(code: &str) -> Option<&'static str> {
    MODELS.iter().flat_map(|m| m.langs).find(|l| l.0 == code).map(|l| l.1)
}

/// Whether the language puts spaces between words, so that the next dictation needs one before it.
pub fn has_spaces(code: &str) -> bool {
    !["ja", "zh", "yue", "th", "lo", "km", "my"].contains(&code.split('-').next().unwrap_or(code))
}

/// The language for a system locale such as "uk-UA" or "pt_BR.UTF-8".
pub fn from_locale(locale: &str) -> Option<&'static str> {
    let l = locale.to_lowercase().replace('_', "-");
    let base = l.split(['-', '.', '@']).next()?;
    let code = match base {
        "zh" if ["tw", "hk", "mo", "hant"].iter().any(|r| l.contains(r)) => "zh-Hant",
        "zh" => "zh-Hans",
        "no" | "nb" => "no-Bokmål",
        "nn" => "no-Nynorsk",
        "uz" => "uz-Latn",
        "ku" => "ku-Kurmanji",
        "ckb" => "ku-Sorani",
        b => b,
    };
    MODELS.iter().flat_map(|m| m.langs).find(|l| l.0 == code).map(|l| l.0)
}

/// The model to use for each of `codes`. English is in two of them, so it shares one with another chosen language.
pub fn models_for(codes: &[&str]) -> Vec<Option<&'static Model>> {
    let having = |code: &str| MODELS.iter().filter(|m| m.langs.iter().any(|l| l.0 == code)).collect::<Vec<_>>();
    let needed: Vec<&str> = codes.iter().map(|c| having(c)).filter(|m| m.len() == 1).map(|m| m[0].name).collect();
    codes.iter().map(|c| {
        let m = having(c);
        m.iter().find(|m| needed.contains(&m.name)).or(m.first()).copied()
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_named_once() {
        let v = all();
        for (i, l) in v.iter().enumerate() {
            assert!(v[i + 1..].iter().all(|m| m.0 != l.0 && m.1 != l.1), "{l:?}");
        }
    }

    #[test]
    fn english_shares_a_model() {
        let names = |c: &[&str]| models_for(c).iter().map(|m| m.map_or("", |m| m.name)).collect::<Vec<_>>();
        assert_eq!(names(&["en"]), ["en-ru-uk"]);
        assert_eq!(names(&["en", "uk"]), ["en-ru-uk", "en-ru-uk"]);
        assert_eq!(names(&["en", "es"]), ["en-es-it-pt", "en-es-it-pt"]);
        assert_eq!(names(&["en", "de", "xx"]), ["en-ru-uk", "fr-de", ""]);
    }

    #[test]
    fn locales() {
        assert_eq!(from_locale("uk-UA"), Some("uk"));
        assert_eq!(from_locale("pt_BR.UTF-8"), Some("pt"));
        assert_eq!(from_locale("zh-TW"), Some("zh-Hant"));
        assert_eq!(from_locale("nb-NO"), Some("no-Bokmål"));
        assert_eq!(from_locale("C"), None);
    }
}
