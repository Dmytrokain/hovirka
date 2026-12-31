//! What the user sees and hears of a dictation: the label, the icon, the sounds and the cards. Nothing here touches
//! the system: things happen to a `Flow`, and it says what to do, so that every way a dictation can go is tested.

use std::ops::Range;
use std::time::{Duration, Instant};

use crate::cloud::Service;
use crate::icon::State;
use crate::keys::TAP;
use crate::label::Mood;
use crate::sounds::Sound;
use crate::tr::{fill, tr};
use crate::langs;

const PROBLEM_FOR: Duration = Duration::from_millis(2500);
const NOTICE_FOR: Duration = Duration::from_secs(5);
/// Longer than the check mark stays: a card sent sooner could come up in a gap of the next dictation.
const CHECKED_FOR: Duration = Duration::from_secs(1);

#[derive(PartialEq)]
pub(super) enum Effect {
    /// The next label has nothing beside the wave.
    NoTags,
    Show(Mood, String),
    Words(String, Vec<Range<usize>>),
    /// The check mark. Nothing may hide the label after it.
    Done,
    Hide,
    Play(Sound),
    Card(String, String),
}

/// By hand, as `Mood` has no `Debug` of its own.
#[cfg(test)]
impl std::fmt::Debug for Effect {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Effect::NoTags => write!(f, "NoTags"),
            Effect::Show(mood, text) => write!(f, "Show({}, {text:?})", *mood as u8),
            Effect::Words(text, marks) => write!(f, "Words({text:?}, {marks:?})"),
            Effect::Done => write!(f, "Done"),
            Effect::Hide => write!(f, "Hide"),
            Effect::Play(sound) => write!(f, "Play({sound:?})"),
            Effect::Card(title, note) => write!(f, "Card({title:?}, {note:?})"),
        }
    }
}

/// A card to show once nothing is going on. Of several, only the most important one.
#[derive(Debug, PartialEq)]
pub(super) struct Card {
    pub(super) rank: Rank,
    pub(super) title: String,
    pub(super) note: String,
}

#[derive(Debug, PartialEq, PartialOrd)]
pub(super) enum Rank {
    Greeting,
    Remembered,
    Counted,
}

/// The dictation whose key is held, or that is locked.
struct Recording {
    lang: String,
    since: Instant,
    /// Sound has come from the microphone.
    heard: bool,
    sounded: bool,
    locked: bool,
    /// Nothing will come of it.
    failed: bool,
    live: String,
    marks: Vec<Range<usize>>,
}

/// What is on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Screen {
    #[default]
    Nothing,
    /// The recording that is going on.
    Recording,
    /// A recording that another one took over from, still up until that one shows.
    Old,
    /// A dictation that waits for its text.
    Waiting,
    /// A problem or a notice, until then.
    Message(Instant),
}

#[derive(Default)]
pub(super) struct Flow {
    recording: Option<Recording>,
    show_after: Duration,
    /// Released, and the microphone still listens for the last word.
    stopping: bool,
    /// Dictations being recognized, rewritten or typed.
    pending: u32,
    rewriting: Option<Service>,
    /// What went wrong meanwhile, to be told once nobody is dictating.
    failed: Option<String>,
    screen: Screen,
    /// A check mark is on screen until then.
    checked: Option<Instant>,
    card: Option<Card>,
    out: Vec<Effect>,
}

impl Flow {
    /// What to do about all that has happened since the last call.
    pub(super) fn effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.out)
    }

    /// A combination that grew out of the key already held takes over, too.
    pub(super) fn start(&mut self, lang: String, at: Instant, hands_free: bool) {
        if self.screen == Screen::Recording {
            self.screen = Screen::Old;
        }
        // With two taps in use, a tap mustn't show anything: what's beside the wave is read only on appearing.
        self.show_after = if hands_free { TAP } else { super::SHOW_AFTER };
        self.recording = Some(Recording { lang, since: at, heard: false, sounded: false, locked: false, failed: false, live: String::new(), marks: Vec::new() });
    }

    /// The language being recorded, and since when.
    pub(super) fn recording(&self) -> Option<(&str, Instant)> {
        self.recording.as_ref().map(|r| (r.lang.as_str(), r.since))
    }

    pub(super) fn locked(&mut self) {
        if let Some(r) = &mut self.recording {
            r.locked = true;
        }
    }

    /// The microphone delivers sound.
    pub(super) fn heard(&mut self) {
        if let Some(r) = &mut self.recording {
            r.heard = true;
        }
    }

    pub(super) fn mic_failed(&mut self) {
        self.stopping = false;
        if let Some(r) = &mut self.recording {
            r.failed = true;
        }
    }

    pub(super) fn stop(&mut self, at: Instant, now: Instant) {
        let Some(r) = self.recording.take() else { return };
        // A shorter one is thrown away by `audio`.
        let long = at.saturating_duration_since(r.since) >= TAP;
        self.stopping = long && !r.failed;
        if self.screen != Screen::Recording || r.failed || !long || r.live.is_empty() && self.rewriting.is_some() {
            return self.settle(now);
        }
        self.screen = Screen::Waiting;
        // The live text stays up until the final text is typed.
        if r.live.is_empty() {
            self.out.push(Effect::Show(Mood::Working, tr("Transcribing…").into()));
        }
    }

    /// Cancelling says nothing.
    pub(super) fn cancel(&mut self, now: Instant) {
        self.recording = None;
        self.settle(now);
    }

    /// The audio of a dictation is complete: its text will be there, or not, and then `settled`.
    pub(super) fn ended(&mut self) {
        self.stopping = false;
        self.pending += 1;
    }

    /// Recognition and typing are over for one dictation, whatever came of it.
    pub(super) fn settled(&mut self, now: Instant) {
        self.pending = self.pending.saturating_sub(1);
        self.settle(now);
    }

    fn outstanding(&self) -> u32 {
        self.pending + u32::from(self.stopping)
    }

    /// The words so far.
    pub(super) fn words(&mut self, text: String, marks: Vec<Range<usize>>) {
        // While earlier dictations aren't done, the words are theirs.
        if self.outstanding() > 0 {
            return;
        }
        let Some(r) = &mut self.recording else { return };
        (r.live, r.marks) = (text, marks);
        if self.screen == Screen::Recording {
            self.show_recording();
        }
    }

    fn show_recording(&mut self) {
        let Some(r) = &self.recording else { return };
        self.screen = Screen::Recording;
        self.out.push(if r.live.is_empty() {
            Effect::Show(Mood::Listening, fill("Listening · {language}", &[("language", langs::name(&r.lang).map_or("?", |n| tr(n)))]))
        } else {
            Effect::Words(r.live.clone(), r.marks.clone())
        });
    }

    /// A problem in red, with its sound.
    fn show_problem(&mut self, text: String, until: Instant) {
        self.screen = Screen::Message(until);
        self.out.push(Effect::Show(Mood::Problem, text));
        self.out.push(Effect::Play(Sound::Problem));
    }

    pub(super) fn problem(&mut self, text: String, now: Instant) {
        let earlier = self.outstanding() > 0;
        match &mut self.recording {
            // Of an earlier dictation: it waits, so that its sound isn't recorded.
            Some(_) if earlier => self.failed = Some(text),
            recording => {
                if let Some(r) = recording {
                    r.failed = true;
                }
                self.show_problem(text, now + PROBLEM_FOR);
            }
        }
    }

    pub(super) fn notice(&mut self, text: String, now: Instant) {
        if self.recording.is_none() {
            self.screen = Screen::Message(now + NOTICE_FOR);
            self.out.push(Effect::NoTags);
            self.out.push(Effect::Show(Mood::Working, text));
        }
    }

    pub(super) fn rewriting(&mut self, service: Service, now: Instant) {
        self.rewriting = Some(service);
        if self.recording.is_none() {
            self.settle(now);
        }
    }

    /// The service has answered, or failed: `typed` says whether a text was typed then, `why` what went wrong.
    pub(super) fn rewritten(&mut self, typed: bool, why: Option<String>, now: Instant) {
        self.rewriting = None;
        if why.is_some() {
            self.failed = why;
        } else if typed {
            self.typed(now);
            // Another dictation waits for its turn.
            if self.recording.is_none() && self.screen == Screen::Waiting && self.outstanding() > 1 {
                self.out.push(Effect::Show(Mood::Working, tr("Transcribing…").into()));
            }
            return;
        }
        if self.recording.is_none() {
            self.settle(now);
        }
    }

    /// A dictation's text is typed. It isn't `settled` yet.
    pub(super) fn typed(&mut self, now: Instant) {
        if self.failed.is_some() {
            return; // what is told next has a sound of its own
        }
        // Not into the microphone of a recording that has begun.
        if !self.recording.as_ref().is_some_and(|r| r.sounded) {
            self.out.push(Effect::Play(Sound::Done));
        }
        if self.screen == Screen::Waiting && self.outstanding() <= 1 && self.rewriting.is_none() {
            (self.screen, self.checked) = (Screen::Nothing, Some(now + CHECKED_FOR));
            self.out.push(Effect::Done);
        }
    }

    /// Shows what is left to show when something is over.
    fn settle(&mut self, now: Instant) {
        if self.recording.is_some() {
            return;
        }
        if let Some(why) = self.failed.take() {
            self.out.push(Effect::NoTags);
            return self.show_problem(why, now + NOTICE_FOR);
        }
        if matches!(self.screen, Screen::Message(until) if until > now) {
            return;
        }
        if let Some(service) = self.rewriting {
            self.screen = Screen::Waiting;
            self.out.push(Effect::NoTags);
            self.out.push(Effect::Show(Mood::Ai, tr(service.working()).into()));
        } else if self.screen != Screen::Waiting || self.outstanding() == 0 {
            self.hide();
        }
    }

    /// Only what is there: a needless hiding would take the check mark or a card off the screen.
    fn hide(&mut self) {
        if self.screen != Screen::Nothing {
            self.screen = Screen::Nothing;
            self.out.push(Effect::Hide);
        }
    }

    pub(super) fn card(&mut self, card: Card) {
        if self.card.as_ref().is_none_or(|c| card.rank >= c.rank) {
            self.card = Some(card);
        }
    }

    /// Whatever only waits for its time. Call it after anything has happened, and at `wake`.
    pub(super) fn tick(&mut self, now: Instant) {
        if matches!(self.screen, Screen::Message(until) if until <= now) {
            if self.recording.is_some() {
                self.hide();
            } else {
                self.settle(now);
            }
        }
        if self.recording.as_ref().is_some_and(|r| !r.failed && now.saturating_duration_since(r.since) >= self.show_after) && self.screen != Screen::Recording {
            self.show_recording();
        }
        if let Some(r) = &mut self.recording {
            // Not for a short press: modifiers are tapped all the time.
            if r.heard && !r.sounded && !r.failed && (r.locked || now.saturating_duration_since(r.since) >= TAP) {
                r.sounded = true;
                self.out.push(Effect::Play(Sound::Start));
            }
        }
        self.checked = self.checked.filter(|&until| until > now);
        let quiet = self.recording.is_none() && self.outstanding() == 0 && self.rewriting.is_none();
        if quiet && self.screen == Screen::Nothing && self.checked.is_none()
            && let Some(c) = self.card.take()
        {
            self.out.push(Effect::Card(c.title, c.note));
        }
    }

    /// When `tick` has something to do next, if ever.
    pub(super) fn wake(&self, now: Instant) -> Option<Instant> {
        let recording = self.recording.iter().flat_map(|r| [r.since + self.show_after, r.since + TAP]);
        let message = if let Screen::Message(until) = self.screen { Some(until) } else { None };
        recording.filter(|&t| t > now).chain(message).chain(self.checked).min()
    }

    pub(super) fn icon(&self, now: Instant, paused: bool) -> State {
        // A tap doesn't make it blink.
        if self.recording.as_ref().is_some_and(|r| !r.failed && (r.locked || now.saturating_duration_since(r.since) >= self.show_after)) {
            State::Listening
        } else if self.rewriting.is_some() {
            State::Ai
        } else if self.outstanding() > 0 {
            State::Thinking
        } else if paused {
            State::Paused
        } else {
            State::Idle
        }
    }
}

#[cfg(test)]
mod tests;
