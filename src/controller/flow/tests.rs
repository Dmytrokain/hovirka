//! Every way a dictation can go: what is on screen, what is heard, and what the icon shows.

use super::Effect::*;
use super::*;

/// A dictation as the controller sees it, with a clock of its own.
struct Run {
    flow: Flow,
    zero: Instant,
    now: u64,
}

impl Run {
    fn new() -> Run {
        Run { flow: Flow::default(), zero: Instant::now(), now: 0 }
    }

    fn now(&self) -> Instant {
        self.zero + Duration::from_millis(self.now)
    }

    /// Lets the time pass, and gives all that was done.
    fn at(&mut self, ms: u64) -> Vec<Effect> {
        self.now = ms;
        self.flow.tick(self.now());
        self.flow.effects()
    }

    fn start(&mut self, ms: u64) -> Vec<Effect> {
        self.now = ms;
        self.flow.start("uk".into(), self.now(), false);
        self.at(ms)
    }

    fn stop(&mut self, ms: u64) -> Vec<Effect> {
        self.now = ms;
        self.flow.stop(self.now(), self.now());
        self.at(ms)
    }

    fn icon(&self) -> State {
        self.flow.icon(self.now(), false)
    }

    /// Held for a second, heard, released, and its audio is complete.
    fn spoken(&mut self) {
        self.start(0);
        self.flow.heard();
        self.at(400);
        self.stop(1000);
        self.flow.ended();
        self.flow.effects();
    }

    fn typed(&mut self) -> Vec<Effect> {
        self.flow.typed(self.now());
        self.at(self.now)
    }

    fn settled(&mut self) -> Vec<Effect> {
        self.flow.settled(self.now());
        self.at(self.now)
    }
}

fn listening() -> Effect {
    Show(Mood::Listening, fill("Listening · {language}", &[("language", tr(langs::name("uk").unwrap()))]))
}

fn transcribing() -> Effect {
    Show(Mood::Working, tr("Transcribing…").into())
}

fn ai() -> Effect {
    Show(Mood::Ai, tr(Service::Claude.working()).into())
}

fn red(text: &str) -> Effect {
    Show(Mood::Problem, text.into())
}

#[test]
fn a_tap_shows_and_says_nothing() {
    for held in [50, 250] {
        let mut r = Run::new();
        assert_eq!(r.start(0), []);
        r.flow.heard();
        assert_eq!(r.at(held.min(100)), []);
        assert_eq!(r.icon(), State::Idle);
        assert_eq!(r.stop(held), []);
        assert_eq!(r.at(2000), []);
        assert_eq!(r.icon(), State::Idle);
    }
}

#[test]
fn a_tap_that_showed_the_label_takes_it_away() {
    let mut r = Run::new();
    r.start(0);
    assert_eq!(r.at(200), [listening()]);
    assert_eq!(r.stop(280), [Hide]);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn a_dictation() {
    let mut r = Run::new();
    r.start(0);
    r.flow.heard();
    assert_eq!(r.at(200), [listening()]);
    assert_eq!(r.icon(), State::Listening);
    // Only once it's held longer than a tap.
    assert_eq!(r.at(299), []);
    assert_eq!(r.at(300), [Play(Sound::Start)]);
    assert_eq!(r.at(900), []);
    assert_eq!(r.stop(1000), [transcribing()]);
    assert_eq!(r.icon(), State::Thinking);
    r.flow.ended();
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    // Nothing hides the check mark.
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn the_start_is_told_only_once_the_microphone_listens() {
    let mut r = Run::new();
    r.start(0);
    assert_eq!(r.at(600), [listening()]);
    r.flow.heard();
    assert_eq!(r.at(700), [Play(Sound::Start)]);
    assert_eq!(r.at(900), []);
}

#[test]
fn live_words_stay_up_until_they_are_typed() {
    let mut r = Run::new();
    r.start(0);
    r.at(200);
    r.flow.words("Добрий день".into(), Vec::new());
    assert_eq!(r.at(500), [Words("Добрий день".into(), Vec::new())]);
    assert_eq!(r.stop(1000), []);
    r.flow.ended();
    // A late update of those words is of no use.
    r.flow.words("Добрий день усім".into(), Vec::new());
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
}

#[test]
fn without_a_key_held() {
    let mut r = Run::new();
    r.flow.start("uk".into(), r.now(), true);
    r.flow.heard();
    // The second tap, let go: it goes on.
    r.flow.locked();
    assert_eq!(r.at(120), [Play(Sound::Start)]);
    assert_eq!(r.icon(), State::Listening);
    assert_eq!(r.at(300), [listening()]);
    assert_eq!(r.stop(5000), [transcribing()]);
    r.flow.ended();
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn cancelling_is_silent() {
    // With Esc or another key, before and after anything showed, and the undo combination, which does the same.
    for held in [100, 250, 2000] {
        let mut r = Run::new();
        r.start(0);
        r.flow.heard();
        r.at(held);
        r.flow.cancel(r.now());
        let after = r.at(held);
        assert_eq!(after, if held < 200 { vec![] } else { vec![Hide] });
        assert_eq!(r.at(3000), []);
        assert_eq!(r.icon(), State::Idle);
    }
}

#[test]
fn a_combination_takes_over() {
    let mut r = Run::new();
    r.start(0);
    r.at(250);
    r.start(260);
    r.flow.heard();
    // The first one's label stays until the second one shows.
    assert_eq!(r.at(459), []);
    assert_eq!(r.at(460), [listening()]);
    // Or is taken away, if the second one is only tapped.
    let mut r = Run::new();
    r.start(0);
    r.at(250);
    r.start(260);
    assert_eq!(r.stop(300), [Hide]);
}

#[test]
fn no_speech() {
    let mut r = Run::new();
    r.spoken();
    r.flow.problem("Мови не чутно".into(), r.now());
    assert_eq!(r.at(1100), [red("Мови не чутно"), Play(Sound::Problem)]);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
    assert_eq!(r.at(3600), [Hide]);
}

#[test]
fn the_microphone_fails() {
    // While the key is held: no start sound, the problem stays when the key is let go, and nothing is awaited.
    let mut r = Run::new();
    r.start(0);
    r.flow.mic_failed();
    r.flow.problem("Мікрофон".into(), r.now());
    assert_eq!(r.at(10), [red("Мікрофон"), Play(Sound::Problem)]);
    r.flow.heard();
    assert_eq!(r.at(900), []);
    assert_eq!(r.icon(), State::Idle);
    assert_eq!(r.stop(1000), []);
    assert_eq!(r.icon(), State::Idle);
    assert_eq!(r.at(2600), [Hide]);
    // Or after it.
    let mut r = Run::new();
    r.start(0);
    r.at(400);
    r.stop(500);
    r.flow.mic_failed();
    r.flow.problem("Мікрофон".into(), r.now());
    assert_eq!(r.at(600), [red("Мікрофон"), Play(Sound::Problem)]);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn the_model_fails_while_the_key_is_held() {
    let mut r = Run::new();
    r.start(0);
    r.flow.heard();
    r.flow.problem("Немає моделі".into(), r.now());
    r.at(10);
    assert_eq!(r.at(900), []);
    assert_eq!(r.stop(1000), []);
    r.flow.ended();
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn nothing_but_hesitation() {
    let mut r = Run::new();
    r.spoken();
    assert_eq!(r.settled(), [Hide]);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn rewriting_that_succeeds() {
    let mut r = Run::new();
    r.spoken();
    r.flow.rewriting(Service::Claude, r.now());
    assert_eq!(r.at(1100), [NoTags, ai()]);
    assert_eq!(r.icon(), State::Ai);
    r.flow.rewritten(true, None, r.now());
    assert_eq!(r.at(3000), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn rewriting_that_fails_or_cant_be_typed() {
    // What was said is typed in the one case, and nothing in the other; both are told in red.
    for typed in [true, false] {
        let mut r = Run::new();
        r.spoken();
        r.flow.rewriting(Service::Claude, r.now());
        r.at(1100);
        r.flow.rewritten(typed, Some("Не переписано".into()), r.now());
        assert_eq!(r.at(3000), [NoTags, red("Не переписано"), Play(Sound::Problem)]);
        assert_eq!(r.settled(), []);
        assert_eq!(r.icon(), State::Idle);
        assert_eq!(r.at(8000), [Hide]);
    }
}

#[test]
fn a_dictation_while_rewriting() {
    let mut r = Run::new();
    r.spoken();
    r.flow.rewriting(Service::Claude, r.now());
    r.at(1100);
    r.start(2000);
    r.flow.heard();
    assert_eq!(r.at(2300), [listening(), Play(Sound::Start)]);
    assert_eq!(r.icon(), State::Listening);
    // A failure meanwhile waits, and so does its sound.
    r.flow.rewritten(true, Some("Не переписано".into()), r.now());
    assert_eq!(r.at(2500), []);
    assert_eq!(r.settled(), []);
    assert_eq!(r.stop(3000), [transcribing()]);
    r.flow.ended();
    assert_eq!(r.typed(), []);
    assert_eq!(r.settled(), [NoTags, red("Не переписано"), Play(Sound::Problem)]);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn cancelling_a_dictation_while_rewriting_brings_the_spark_back() {
    let mut r = Run::new();
    r.spoken();
    r.flow.rewriting(Service::Claude, r.now());
    r.at(1100);
    r.start(2000);
    assert_eq!(r.at(2200), [listening()]);
    r.flow.cancel(r.now());
    assert_eq!(r.at(2250), [NoTags, ai()]);
    assert_eq!(r.icon(), State::Ai);
}

#[test]
fn a_dictation_released_while_rewriting_waits_its_turn() {
    let mut r = Run::new();
    r.spoken();
    r.flow.rewriting(Service::Claude, r.now());
    r.at(1100);
    r.start(2000);
    r.at(2200);
    assert_eq!(r.stop(3000), [NoTags, ai()]);
    r.flow.ended();
    r.flow.rewritten(true, None, r.now());
    // The first one is typed: no check mark yet, as the second one is still to come.
    assert_eq!(r.at(3100), [Play(Sound::Done), transcribing()]);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Thinking);
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Idle);
}

#[test]
fn the_next_one_begins_before_the_first_is_typed() {
    let mut r = Run::new();
    r.spoken();
    r.start(1100);
    r.flow.heard();
    assert_eq!(r.at(1500), [listening(), Play(Sound::Start)]);
    // The first one's words, and its sound, stay out of the second.
    r.flow.words("старе".into(), Vec::new());
    assert_eq!(r.typed(), []);
    assert_eq!(r.settled(), []);
    assert_eq!(r.icon(), State::Listening);
    assert_eq!(r.stop(2000), [transcribing()]);
}

#[test]
fn a_tap_doesnt_disturb_a_dictation_that_waits() {
    let mut r = Run::new();
    r.spoken();
    r.start(1100);
    assert_eq!(r.stop(1150), []);
    assert_eq!(r.icon(), State::Thinking);
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
}

#[test]
fn a_new_dictation_during_the_check_mark() {
    let mut r = Run::new();
    r.spoken();
    r.typed();
    r.settled();
    // A tap leaves the check mark alone.
    r.start(1100);
    assert_eq!(r.stop(1150), []);
    r.start(1200);
    assert_eq!(r.at(1400), [listening()]);
}

#[test]
fn a_notice_waits_for_nobody_dictating() {
    let mut r = Run::new();
    r.start(0);
    r.flow.notice("Новина".into(), r.now());
    assert_eq!(r.at(10), []);
    r.flow.cancel(r.now());
    r.flow.notice("Новина".into(), r.now());
    assert_eq!(r.at(20), [NoTags, Show(Mood::Working, "Новина".into())]);
    assert_eq!(r.at(5020), [Hide]);
}

#[test]
fn paused() {
    let mut r = Run::new();
    assert_eq!(r.flow.icon(r.now(), true), State::Paused);
    // A recording that was going on ends, and its text is still to come.
    r.spoken();
    assert_eq!(r.flow.icon(r.now(), true), State::Thinking);
    r.typed();
    r.settled();
    assert_eq!(r.flow.icon(r.now(), true), State::Paused);
}

fn card(rank: Rank, title: &str) -> super::Card {
    super::Card { rank, title: title.into(), note: String::new() }
}

#[test]
fn a_card_waits_until_nothing_goes_on() {
    let mut r = Run::new();
    r.flow.card(card(Rank::Greeting, "greeting"));
    assert_eq!(r.at(0), [Card("greeting".into(), String::new())]);
    assert_eq!(r.at(100), []);

    let mut r = Run::new();
    r.spoken();
    r.flow.card(card(Rank::Counted, "first"));
    assert_eq!(r.typed(), [Play(Sound::Done), Done]);
    assert_eq!(r.settled(), []);
    // The next dictation begins during the check mark: not over that one either.
    r.start(1100);
    r.at(1300);
    r.flow.cancel(r.now());
    assert_eq!(r.at(1400), [Hide]);
    assert_eq!(r.at(2100), [Card("first".into(), String::new())]);
}

#[test]
fn the_most_important_card_wins() {
    let mut r = Run::new();
    r.start(0);
    r.flow.card(card(Rank::Remembered, "word"));
    r.flow.card(card(Rank::Counted, "milestone"));
    r.flow.card(card(Rank::Greeting, "greeting"));
    r.flow.cancel(r.now());
    assert_eq!(r.at(10), [Card("milestone".into(), String::new())]);
}

#[test]
fn wakes_when_something_is_due() {
    let mut r = Run::new();
    assert_eq!(r.flow.wake(r.now()), None);
    r.start(0);
    let ms = |ms| r.zero + Duration::from_millis(ms);
    assert_eq!(r.flow.wake(r.now()), Some(ms(200)));
    assert_eq!(r.flow.wake(ms(200)), Some(ms(300)));
    assert_eq!(r.flow.wake(ms(300)), None);
}
