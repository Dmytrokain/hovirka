//! What "What's new" plays above its list: a conversation becomes text, in several languages, and then a summary. Only
//! what is shown when is here; each system's window draws the `Picture`. Nothing is really heard.

use std::time::Duration;

use crate::talk::Who;
use crate::tr::{self, Ui, tr};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scene {
    /// Whose words are whose.
    Sides,
    /// Each phrase in a language of its own.
    Tongues,
    Summary,
}

impl Scene {
    pub const ALL: [Scene; 3] = [Scene::Sides, Scene::Tongues, Scene::Summary];

    /// What the button that plays it says.
    pub fn name(self) -> &'static str {
        tr(match self {
            Scene::Sides => "Who said what",
            Scene::Tongues => "Several languages",
            Scene::Summary => "AI summary",
        })
    }
}

/// A line of the conversation or of its summary.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// None for a heading of the summary and what is under it with nobody named.
    pub who: Option<Who>,
    pub heading: bool,
    /// What the window calls them.
    pub name: &'static str,
    pub text: String,
    /// The language, once the phrase is whole: "EN".
    pub lang: &'static str,
    /// How far it has appeared, from 0 to 1.
    pub shown: f32,
}

/// What is shown at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub scene: Scene,
    /// How long the recording is, in seconds.
    pub clock: u64,
    /// How loud I am, and the others: from 0 to 1.
    pub loud: [f32; 2],
    pub rows: Vec<Row>,
    /// Whether anything will change without the user. If not, nothing has to be drawn again.
    pub moving: bool,
}

// All times are in milliseconds.
/// From one word to the next.
const WORD: u64 = 230;
/// For a line to appear.
const APPEARING: u64 = 300;
/// When all of a scene is there, and when the next one begins.
const WHOLE: u64 = 6000;
const LONG: u64 = 8200;
/// What the clock shows as a scene begins, in seconds.
const CLOCK: u64 = 4;

/// Who, the text, its language, and when it begins.
type Line = (Option<Who>, &'static str, &'static str, u64);

fn lines(scene: Scene) -> Vec<Line> {
    const ME: Option<Who> = Some(Who::Me);
    const OTHERS: Option<Who> = Some(Who::Others);
    match scene {
        Scene::Sides => vec![
            (ME, tr("Are the mockups on time?"), "", 200),
            (OTHERS, tr("The main screen is ready."), "", 1700),
            (OTHERS, tr("The rest comes on Thursday."), "", 3100),
            (ME, tr("Great, thank you!"), "", 4500),
        ],
        // I speak the language of the windows, and the others one of their own.
        Scene::Tongues => {
            let uk = tr::now() == Ui::Ukrainian;
            // not translated:
            let (mine, theirs) = if uk { ("UK", "EN") } else { ("EN", "ES") };
            let first = if uk { "Almost done, I need one more day." } else { "Casi listos, necesito un día más." };
            let second = if uk { "Thursday works for me." } else { "El jueves me va bien." };

            vec![
                (ME, tr("Hi! How are the mockups?"), mine, 200),
                (OTHERS, first, theirs, 1700),
                (ME, tr("Good, until Thursday then."), mine, 3300),
                (OTHERS, second, theirs, 4500),
            ]
        }
        Scene::Summary => vec![
            (None, tr("Agreed"), "", 300),
            (None, tr("Show the mockups on Friday at 11:00"), "", 800),
            (None, tr("To do"), "", 1700),
            (ME, tr("Write to Mark about the texts"), "", 2200),
            (OTHERS, tr("Send the mockups on Thursday"), "", 3000),
        ],
    }
}

/// Plays the scenes, each once by itself, and then any the user chooses.
pub struct Play {
    scene: Scene,
    at: Duration,
    /// Whether it goes on to the next by itself.
    auto: bool,
    /// The user wants no animations: each scene is shown whole.
    still: bool,
}

impl Play {
    pub fn new(still: bool, now: Duration) -> Play {
        Play { scene: Scene::ALL[0], at: now, auto: !still, still }
    }

    /// The user chose this one.
    pub fn play(&mut self, scene: Scene, now: Duration) {
        (self.scene, self.at, self.auto) = (scene, now, false);
    }

    pub fn view(&mut self, now: Duration) -> Picture {
        let mut t = now.saturating_sub(self.at).as_millis() as u64;
        let next = Scene::ALL.iter().position(|s| *s == self.scene).and_then(|i| Scene::ALL.get(i + 1)).filter(|_| self.auto);
        if let Some(&next) = next
            && t > LONG
        {
            (self.scene, self.at, t) = (next, now, 0);
        }
        let moving = !self.still && (t < WHOLE || (self.auto && self.scene != Scene::Summary));
        if self.still {
            t = WHOLE;
        }
        t = t.min(WHOLE);

        let summary = self.scene == Scene::Summary;
        let mut loud = [0.0; 2];
        let mut rows = Vec::new();
        for (who, text, lang, from) in lines(self.scene) {
            let Some(since) = t.checked_sub(from) else { continue };
            let words = text.split(' ').count() as u64;
            let said = (since / WORD + 1).min(words);
            if let Some(who) = who
                && !summary
                && since < words * WORD
            {
                loud[who as usize] = 0.5 + 0.45 * (t as f32 / 120.0).sin();
            }
            let heading = [tr("Agreed"), tr("To do")].contains(&text);
            rows.push(Row {
                who,
                heading,
                name: match who {
                    None => "",
                    Some(Who::Me) => tr("Me"),
                    // By then the user has named them.
                    Some(Who::Others) if summary => tr("Olena"),
                    Some(Who::Others) => tr("Others"),
                },
                text: if summary { text.into() } else { text.split(' ').take(said as usize).collect::<Vec<_>>().join(" ") },
                lang: if said == words { lang } else { "" },
                shown: (since as f32 / APPEARING as f32).min(1.0),
            });
        }
        Picture { scene: self.scene, clock: CLOCK + t / 1000, loud, rows, moving }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(t: u64) -> Duration {
        Duration::from_millis(t)
    }

    #[test]
    fn plays_each_once_and_rests() {
        for speaks in [Ui::English, Ui::Ukrainian] {
            tr::set(speaks);
            let mut p = Play::new(false, ms(500));
            let all: Vec<Picture> = (0..1000).map(|i| p.view(ms(500 + i * 40))).collect();
            let mut scenes: Vec<Scene> = all.iter().map(|v| v.scene).collect();
            scenes.dedup();
            assert_eq!(scenes, Scene::ALL);
            let last = all.last().unwrap();
            assert!(!last.moving && last.rows.len() == 5 && last.loud == [0.0; 2]);
            for (v, next) in all.iter().zip(&all[1..]) {
                // While it rests nothing changes, or the window would stop too soon.
                assert!(v.moving || v == next);
                assert!(v.loud.iter().all(|l| (0.0..=1.0).contains(l)) && v.loud.contains(&0.0), "one at a time");
            }
            // Both sides are heard, and each phrase has its language only once it's whole.
            assert!((0..2).all(|i| all.iter().any(|v| v.loud[i] > 0.5)));
            let whole = lines(Scene::Tongues);
            for row in all.iter().filter(|v| v.scene == Scene::Tongues).flat_map(|v| &v.rows) {
                assert_eq!(!row.lang.is_empty(), whole.iter().any(|l| l.1 == row.text));
            }
        }
    }

    #[test]
    fn what_is_chosen_stays() {
        let mut p = Play::new(false, ms(0));
        p.play(Scene::Sides, ms(1000));
        assert!(p.view(ms(1100)).rows.is_empty() && p.view(ms(1100)).moving);
        let v = p.view(ms(90_000));
        assert!(v.scene == Scene::Sides && !v.moving && v.rows.len() == 4 && v.rows.iter().all(|r| r.shown == 1.0));
        // Before its time, as a clock can go back.
        p.view(ms(0));
    }

    #[test]
    fn without_animations_each_is_whole_at_once() {
        let mut p = Play::new(true, ms(0));
        for scene in Scene::ALL {
            p.play(scene, ms(10));
            let v = p.view(ms(10));
            assert!(!v.moving && v.scene == scene && v.rows.len() == lines(scene).len());
            assert_eq!(p.view(ms(50_000)), v);
        }
    }
}
