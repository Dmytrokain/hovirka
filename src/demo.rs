//! The stage of the welcome tour and of "What's new": it plays what a feature does, and the user can try it. Only what
//! happens when is here, the same on every system; each system's window draws the `View`. Nothing is really heard.

use std::time::Duration;

use crate::cloud::Service;
use crate::label::signs::{self, Line};
use crate::slang::{Chosen, SETS};
use crate::text::fillers;
use crate::tr::{self, Ui, tr};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Demo {
    Hold,
    Free,
    Line,
    Um,
    Undo,
    Name,
    Snippet,
    /// The user's own snippet, as they type it.
    Own,
    Friendlier,
    Shorter,
    English,
    /// A sentence of a ready set, by its place in `slang::SETS`.
    Slang(usize),
    /// What the line below the words turns into: a check mark once it's typed, a spark while an AI service works, and
    /// a flat red line when nothing was heard.
    Typed,
    Works,
    Bad,
}

impl Demo {
    fn has_sign(self) -> bool {
        matches!(self, Demo::Typed | Demo::Works | Demo::Bad)
    }
}

/// What the user chose beside the stage; it plays along.
#[derive(Clone, Debug)]
pub struct Options {
    /// Whether spoken commands are followed, and sounds of hesitation left out.
    pub commands: bool,
    pub fillers: bool,
    /// What the app is called; empty for its own name.
    pub name: String,
    pub service: Service,
    /// The user's own snippet. Empty for an example.
    pub say: String,
    pub types: String,
    /// How the user has the sets of slang.
    pub slang: Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Plain,
    /// It will be followed, not typed.
    Command,
    /// The last word, which may still change.
    Unsure,
    /// It won't be typed.
    Skipped,
    /// It tells of a problem.
    Problem,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub look: Look,
}

/// What the stage shows at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub demo: Demo,
    /// The text in the program.
    pub typed: String,
    /// Where slang is in it, in bytes.
    pub marks: Vec<std::ops::Range<usize>>,
    /// The words on screen.
    pub words: Vec<Word>,
    /// Beside the wave: "EN".
    pub lang: &'static str,
    /// Whether the key is down.
    pub lit: bool,
    /// How lively the wave is, from 0 to 1.
    pub loud: f32,
    /// How far the line has turned into the spark, and from there into the check mark; and how far the words have been
    /// drawn into that one. All from 0 to 1, and 0 in the demos that aren't about this.
    pub spark: f32,
    pub check: f32,
    pub pull: f32,
    /// What to do with the key.
    pub hint: &'static str,
    /// Whether anything will change without the user. If not, nothing has to be drawn again.
    pub moving: bool,
}

impl View {
    /// Half as wide as the line is with nobody speaking.
    const HALF: f32 = 100.0;

    /// The line below the words, around its middle, with y down.
    pub fn line(&self, now: Duration) -> Line {
        // Its remainder, as a computer may be on for weeks.
        let t = (now.as_millis() % 3_600_000) as f32;
        let wave = std::array::from_fn(|i| {
            let x = i as f32 / (signs::POINTS - 1) as f32;
            let envelope = (std::f32::consts::PI * x).sin().max(0.0).powf(1.6);
            let swing = 0.75 * (x * 21.0 - t / 90.0).sin() + 0.25 * (x * 9.0 + t / 140.0).sin();
            [(x * 2.0 - 1.0) * Self::HALF, -envelope * self.loud * 10.0 * swing]
        });
        signs::between(&signs::between(&wave, &signs::spark(t / 1000.0), self.spark), &signs::check(), self.check)
    }

    /// Its color.
    pub fn color(&self) -> [u8; 3] {
        const WAVE: [f32; 3] = [90.0, 200.0, 250.0];
        const AI: [f32; 3] = [255.0, 143.0, 69.0];
        if self.words.iter().any(|w| w.look == Look::Problem) {
            return [255, 107, 107];
        }
        let ai = self.spark * (1.0 - self.check);
        std::array::from_fn(|c| (WAVE[c] + (AI[c] - WAVE[c]) * ai) as u8)
    }
}

// All times are in milliseconds.
/// From one word to the next.
const WORD: u64 = 240;
/// From the last word to letting the key go.
const AFTER_WORDS: u64 = 450;
/// From letting go to the text: at once, or once it's rewritten.
const WAIT: u64 = 150;
const REWRITE: u64 = 1500;
/// The same where the spark is what is shown.
const SPARK: u64 = 2400;
/// For the line to turn into a sign, and for the check mark to draw the words in, as `label` does it.
const TURNING: u64 = 300;
const PULL: u64 = 400;
/// As many words' time passes while nothing is heard.
const SILENCE: usize = 7;
/// The text appears, or is taken back.
const TYPING: u64 = 450;
/// How long the end stays before the next one.
const PAUSE: u64 = 2600;
/// The second tap has to come this soon.
const TAP: u64 = 700;
/// A dictation with no key held, which nobody ends, stops moving this long after its last word.
const FORGOTTEN: u64 = 5000;
/// What the user typed is shown up to so many characters.
const SAY_MAX: usize = 60;
const TYPES_MAX: usize = 200;
const NAME_MAX: usize = 30;

/// Where the user's own presses have got to, in time since `Stage::at`.
#[derive(Clone, Copy)]
enum User {
    /// Tapped once.
    Once,
    /// Speaking since `down`, until `up` if that has come.
    Speaking { down: u64, up: Option<u64> },
}

pub struct Stage {
    demos: &'static [Demo],
    still: bool,
    demo: Demo,
    /// When this demo began.
    at: Duration,
    /// Whether it goes on to the next by itself, and how many it has finished.
    auto: bool,
    seen: usize,
    /// None while it plays by itself.
    user: Option<User>,
    /// The user holds the key.
    lit: bool,
    /// The sentence of a set as it was last read, and how the user had the sets then: reading it takes a while.
    example: Option<(usize, Chosen, Example)>,
}

/// Parts of a sentence, and which of them are slang.
type Example = Vec<(String, bool)>;

/// What a demo says and what comes of it.
struct Script {
    say: Vec<(String, Look)>,
    /// What is typed; None for the words as said.
    out: Option<String>,
    /// What the program had before.
    before: &'static str,
    /// Whether that is taken back.
    back: bool,
    /// Shown while it's rewritten.
    work: Option<&'static str>,
    lang: &'static str,
    /// Where slang is in what is typed, in bytes.
    marks: Vec<std::ops::Range<usize>>,
}

fn words(text: &str) -> impl Iterator<Item = (String, Look)> + '_ {
    text.split_whitespace().map(|w| (w.to_string(), Look::Plain))
}

fn commands(text: &str) -> impl Iterator<Item = (String, Look)> + '_ {
    words(text).map(|(w, _)| (w, Look::Command))
}

/// By characters, as the user can type anything.
fn cut(text: &str, max: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(max) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.into(),
    }
}

fn first_chars(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn script(demo: Demo, o: &Options, example: &[(String, bool)]) -> Script {
    // The stage speaks the language of the windows.
    let lang = if tr::now() == Ui::Ukrainian { "UK" } else { "EN" }; // not translated
    let mut s = Script { say: Vec::new(), out: None, before: "", back: false, work: None, lang, marks: Vec::new() };
    let plain = |t: &str| words(t).collect::<Vec<_>>();
    // Something said, then the app's name and what is asked of it.
    let ask = |s: &mut Script, said: &str, request: &str, out: &str| {
        let own = cut(&o.name, NAME_MAX);
        let name = if !own.is_empty() { own.as_str() } else if s.lang == "UK" { "Говірка" } else { "Hovirka" }; // not translated
        s.say = words(said).chain(commands(&format!("{name},"))).chain(commands(request)).collect();
        s.out = Some(out.into());
        s.work = Some(tr(o.service.working()));
    };
    match demo {
        Demo::Hold | Demo::Typed => s.say = plain(tr("See you at the office around noon.")),
        Demo::Bad => s.out = Some(String::new()),
        Demo::Free => s.say = plain(tr("No need to hold anything while I talk.")),
        Demo::Line => {
            let line: Vec<_> = if o.commands { commands(tr("new line")).collect() } else { plain(tr("new line,")) };
            s.say = words(tr("Hi Olena,")).chain(line).chain(words(tr("the report is ready."))).collect();
            s.out = Some(tr(if o.commands { "Hi Olena,\nThe report is ready." } else { "Hi Olena, new line, the report is ready." }).into());
        }
        Demo::Um => {
            s.say = plain(tr("Um, the report is uh, ready."));
            if o.fillers {
                // The ones that would really be left out.
                let code = s.lang.to_lowercase();
                s.say.iter_mut().filter(|w| fillers::remove(&w.0, &code).is_empty()).for_each(|w| w.1 = Look::Skipped);
            }
            s.out = Some(tr(if o.fillers { "The report is ready." } else { "Um, the report is uh, ready." }).into());
        }
        Demo::Undo => {
            s.say = if o.commands { commands(tr("Undo that")).collect() } else { plain(tr("Undo that.")) };
            s.before = tr("See you at the office at six.");
            s.out = Some(if o.commands { String::new() } else { format!("{} {}", s.before, tr("Undo that.")) });
            s.back = o.commands;
        }
        Demo::Name => {
            s.say = plain("Код лежить на гітхаб.");
            s.out = Some("Код лежить на GitHub.".into());
            s.lang = "UK"; // not translated
        }
        Demo::Snippet => {
            s.say = plain(tr("See you soon, my signature"));
            s.out = Some(tr("See you soon,\nBest regards, Olena").into());
        }
        Demo::Own => {
            let say = cut(&o.say, SAY_MAX);
            s.say = plain(if say.is_empty() { tr("my address") } else { &say });
            let types = cut(&o.types, TYPES_MAX);
            s.out = Some(if types.is_empty() { tr("12 Garden Street, Kyiv").into() } else { types });
        }
        Demo::Slang(i) => {
            // In the set's own language, whatever the windows speak.
            if let Some(set) = SETS.get(i) {
                s.lang = if set.lang == "uk" { "UK" } else { "EN" }; // not translated
            }
            let mut out = String::new();
            for (part, slang) in example {
                if *slang {
                    s.marks.push(out.len()..out.len() + part.len());
                }
                out += part;
            }
            s.say = plain(&out);
            s.out = Some(out);
        }
        Demo::Friendlier | Demo::Works => ask(&mut s, tr("The report will be late."), tr("make it friendlier"), tr("Just a heads-up: the report will take a little longer!")),
        Demo::Shorter => ask(&mut s, tr("I just wanted to let you know we moved to Friday."), tr("make it shorter"), tr("We moved to Friday.")),
        Demo::English => {
            s.lang = "UK"; // not translated
            ask(&mut s, "Зустріч перенесли на п’ятницю.", "зроби англійською", "The meeting has moved to Friday."); // not translated
        }
    }
    s
}

/// When the key goes down and up as a demo plays by itself.
fn played(demo: Demo, words: usize) -> (u64, u64) {
    let down = if demo == Demo::Free { 900 } else { 500 };
    let words = if demo == Demo::Bad { SILENCE } else { words };
    (down, down + words as u64 * WORD + AFTER_WORDS)
}

/// From letting the key go to the text.
fn wait(demo: Demo, script: &Script) -> u64 {
    match script.work {
        Some(_) if demo == Demo::Works => SPARK,
        Some(_) => REWRITE,
        None => WAIT,
    }
}

/// When nothing more happens after the key is up.
fn end(demo: Demo, up: u64, script: &Script) -> u64 {
    up + wait(demo, script) + TYPING
}

impl Stage {
    /// Plays the demos by itself, from `now` on. `still` is for users who want no animations: they see how each ends.
    pub fn new(demos: &'static [Demo], still: bool, now: Duration) -> Stage {
        let demo = demos.first().copied().unwrap_or(Demo::Hold);
        Stage { demos, still, demo, at: now, auto: !still, seen: 0, user: None, lit: false, example: None }
    }

    /// The user chose this one, or changed something it shows.
    pub fn play(&mut self, demo: Demo, now: Duration) {
        (self.demo, self.at, self.auto, self.user, self.lit) = (demo, now, false, None, false);
    }

    fn since(&self, now: Duration) -> u64 {
        now.saturating_sub(self.at).as_millis() as u64
    }

    /// The user's own press of the key, for `Hold` and `Free`. The others ignore it.
    pub fn press(&mut self, now: Duration) {
        if !matches!(self.demo, Demo::Hold | Demo::Free) || self.lit {
            return;
        }
        let t = self.since(now);
        (self.auto, self.lit) = (false, true);
        self.user = Some(match self.user {
            _ if self.demo == Demo::Hold => {
                self.at = now;
                User::Speaking { down: 0, up: None }
            }
            Some(User::Speaking { down, up: None }) => User::Speaking { down, up: Some(t) },
            Some(User::Once) if t <= TAP => User::Speaking { down: t, up: None },
            _ => {
                self.at = now;
                User::Once
            }
        });
    }

    pub fn release(&mut self, now: Duration) {
        if !self.lit {
            return;
        }
        self.lit = false;
        let t = self.since(now);
        if let (Demo::Hold, Some(User::Speaking { up: up @ None, .. })) = (self.demo, &mut self.user) {
            *up = Some(t);
        }
    }

    /// What the demo of now says.
    fn script(&mut self, o: &Options) -> Script {
        if let Demo::Slang(i) = self.demo
            && !self.example.as_ref().is_some_and(|(of, chosen, _)| *of == i && *chosen == o.slang)
        {
            self.example = SETS.get(i).map(|set| (i, o.slang.clone(), set.example(&o.slang)));
        }
        script(self.demo, o, self.example.as_ref().map_or(&[], |e| &e.2))
    }

    /// Goes on to the next demo, once this one's end has been seen.
    fn advance(&mut self, o: &Options, now: Duration) {
        if !self.goes_on() {
            return;
        }
        let script = self.script(o);
        if self.since(now) <= end(self.demo, played(self.demo, script.say.len()).1, &script) + PAUSE {
            return;
        }
        let here = self.demos.iter().position(|d| *d == self.demo).unwrap_or(0);
        (self.demo, self.at) = (self.demos[(here + 1) % self.demos.len()], now);
        self.seen += 1;
    }

    /// Whether another is to follow: each is shown once, but three are played at least, so that a single one is seen
    /// again and a pair ends with its first.
    fn goes_on(&self) -> bool {
        self.auto && !self.demos.is_empty() && self.seen + 1 < self.demos.len().max(3)
    }

    pub fn view(&mut self, o: &Options, now: Duration) -> View {
        self.advance(o, now);
        let script = self.script(o);
        let n = script.say.len();
        let mut t = self.since(now);
        let (down, up) = match self.user {
            None => {
                let (down, up) = played(self.demo, n);
                (Some(down), Some(up))
            }
            Some(User::Once) => (None, None),
            Some(User::Speaking { down, up }) => (Some(down), up),
        };
        // Without animations only the user's own speaking takes time.
        if self.still && (self.user.is_none() || up.is_some()) {
            t = up.map_or(t, |up| end(self.demo, up, &script));
        }

        let talking = down.is_some_and(|d| t >= d) && up.is_none_or(|u| t < u);
        let said = down.map_or(0, |d| (up.map_or(t, |u| t.min(u)).saturating_sub(d) / WORD).min(n as u64) as usize);
        let after = up.and_then(|u| t.checked_sub(u));
        let wait = wait(self.demo, &script);
        let working = script.work.filter(|_| after.is_some_and(|a| a < wait));

        let full = script.out.clone().unwrap_or_else(|| script.say[..said].iter().map(|w| w.0.as_str()).collect::<Vec<_>>().join(" "));
        let had = script.before;
        let typed = match after.filter(|a| *a >= wait) {
            None => had.into(),
            Some(a) => {
                let part = ((a - wait) as f32 / TYPING as f32).min(1.0);
                let of = |text: &str, part: f32| (text.chars().count() as f32 * part).round() as usize;
                if script.back { first_chars(had, of(had, 1.0 - part)) } else { first_chars(&full, of(&full, part).max(had.chars().count())) }
            }
        };

        // Seconds don't matter here: how much of `long` has passed since `from`, after the key is up.
        let sign = self.demo.has_sign();
        let passed = |from: u64, long: u64| after.filter(|_| sign).map_or(0.0, |a| (a.saturating_sub(from) as f32 / long as f32).min(1.0));
        let eased = |part: f32| 1.0 - (1.0 - part).powi(3);
        let bad = self.demo == Demo::Bad;
        let spark = if script.work.is_some() { eased(passed(0, TURNING)) } else { 0.0 };
        let (check, pull) = if bad { (0.0, 0.0) } else { (eased(passed(wait, TURNING)), passed(wait, PULL).powf(2.2)) };

        let words = match (working, after) {
            (Some(work), _) => vec![Word { text: work.into(), look: Look::Plain }],
            (None, Some(a)) if bad && a >= wait => vec![Word { text: tr("No speech heard").into(), look: Look::Problem }],
            // They stay until the check mark has them.
            (None, Some(_)) if sign && pull < 1.0 => match script.work {
                Some(work) => vec![Word { text: work.into(), look: Look::Plain }],
                None => script.say[..said].iter().map(|w| Word { text: w.0.clone(), look: w.1 }).collect(),
            },
            (None, Some(_)) => Vec::new(),
            (None, None) => (script.say.iter().take(said).enumerate())
                .map(|(k, &(ref text, look))| {
                    let unsure = look == Look::Plain && k + 1 == said && said < n;
                    Word { text: text.clone(), look: if unsure { Look::Unsure } else { look } }
                })
                .collect(),
        };

        // As it plays by itself, the key is shown held, or tapped twice and once.
        let shown = self.auto && match self.demo {
            Demo::Hold => talking,
            Demo::Free => (251..380).contains(&t) || (561..690).contains(&t) || after.is_some_and(|a| a < 180),
            _ => false,
        };
        let loud = if bad { if after.is_some_and(|a| a >= wait) { 0.0 } else { 0.06 } } else if talking && said < n { 1.0 } else if working.is_some() { 0.45 } else if talking { 0.2 } else { 0.06 };
        let hint = match (self.demo, self.user) {
            (Demo::Hold, _) if self.lit => tr("Let go to type it"),
            (Demo::Hold, _) => tr("Press and hold it to try"),
            (Demo::Free, Some(User::Speaking { .. })) => tr("Hands off! Press once to finish"),
            (Demo::Free, Some(User::Once)) if t <= TAP => tr("Once more, quickly"),
            (Demo::Free, _) => tr("Tap it twice to try"),
            _ => "",
        };
        let moving = self.lit || match self.user {
            Some(User::Once) => t <= TAP,
            Some(User::Speaking { down, up: None }) => t < down + n as u64 * WORD + FORGOTTEN,
            Some(User::Speaking { up: Some(up), .. }) => t < end(self.demo, up, &script),
            None => !self.still && (self.goes_on() || up.is_some_and(|up| t < end(self.demo, up, &script))),
        };
        // Only as far as it has been typed.
        let marks = script.marks.iter().filter(|m| m.start < typed.len()).map(|m| m.start..m.end.min(typed.len())).collect();
        View { demo: self.demo, typed, marks, words, lang: script.lang, lit: self.lit || shown, loud, spark, check, pull, hint, moving }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(t: u64) -> Duration {
        Duration::from_millis(t)
    }

    fn options() -> Options {
        Options { commands: true, fillers: true, name: String::new(), service: Service::Claude, say: String::new(), types: String::new(), slang: Chosen::NONE }
    }

    #[test]
    fn what_the_user_leaves_unfinished_comes_to_rest() {
        let (mut s, o) = (Stage::new(&[Demo::Free], false, ms(0)), options());
        s.press(ms(100));
        assert!(s.view(&o, ms(60_000)).moving); // still held
        s.release(ms(60_000));
        assert!(!s.view(&o, ms(60_040)).moving);
        for t in [70_000, 70_300] {
            s.press(ms(t));
            s.release(ms(t + 80));
        }
        assert!(s.view(&o, ms(71_000)).moving);
        let v = s.view(&o, ms(90_000));
        assert!(!v.moving && !v.words.is_empty() && v.hint == "Hands off! Press once to finish");
    }

    /// Each sign comes in its time, and the last picture still shows it.
    #[test]
    fn the_line_turns_into_the_signs() {
        const ALL: &[Demo] = &[Demo::Typed, Demo::Works, Demo::Bad];
        let o = options();
        for still in [false, true] {
            for &demo in ALL {
                let mut s = Stage::new(ALL, still, ms(0));
                s.play(demo, ms(0));
                let seen: Vec<View> = (0..400).map(|i| s.view(&o, ms(i * 25))).collect();
                let last = seen.last().unwrap();
                assert!(!last.moving && last.demo == demo);
                let checked = demo != Demo::Bad;
                assert_eq!((last.check, last.pull, last.typed.is_empty()), if checked { (1.0, 1.0, false) } else { (0.0, 0.0, true) }, "{demo:?}");
                assert_eq!(last.words.iter().map(|w| w.look).collect::<Vec<_>>(), if checked { vec![] } else { vec![Look::Problem] });
                assert_eq!(last.color(), if checked { [90, 200, 250] } else { [255, 107, 107] });
                if still {
                    continue;
                }
                // The spark is there for a good while, and only where a service works.
                let sparks = seen.iter().filter(|v| v.spark == 1.0 && v.check == 0.0).count();
                assert_eq!(sparks > 60, demo == Demo::Works, "{demo:?}: {sparks}");
                for (v, next) in seen.iter().zip(&seen[1..]) {
                    assert!(next.check >= v.check && next.pull >= v.pull);
                    // The words are there until they have been drawn in.
                    assert!(!(checked && v.check > 0.0 && v.pull < 1.0) || !v.words.is_empty());
                }
            }
        }
        // By itself, it shows each once.
        let mut s = Stage::new(ALL, false, ms(0));
        let mut played: Vec<Demo> = (0..1000).map(|i| s.view(&o, ms(i * 30)).demo).collect();
        played.dedup();
        assert_eq!(played, ALL);
        // The others are as they were.
        s.play(Demo::Friendlier, ms(50_000));
        assert!((0..300).all(|i| { let v = s.view(&o, ms(50_000 + i * 30)); v.spark == 0.0 && v.check == 0.0 && v.pull == 0.0 }));
    }

    #[test]
    fn takes_whatever_comes() {
        // Nothing to show, a clock that goes back, and words that get fewer midway.
        let mut s = Stage::new(&[], false, ms(1000));
        s.press(ms(0));
        s.release(ms(0));
        s.view(&options(), ms(0));
        let long = Options { say: "ї".repeat(500), types: "є\n".repeat(500), ..options() };
        s.play(Demo::Own, ms(0));
        assert!(s.view(&long, ms(800)).words[0].text.chars().count() <= SAY_MAX + 1);
        assert!(s.view(&long, ms(60_000)).typed.chars().count() <= TYPES_MAX + 1);
        s.view(&options(), ms(60_000));
    }
}
