//! The one conversation that is being recorded, in the running app: follows the window's orders, writes down what is
//! said as it comes, and tells the window.

use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use super::record::{Event, Recording};
use super::store::{Change, Store};
use super::wire::{Now, Order};
use crate::tr::tr;

/// A recording as the desk needs it: `record::Recording`, or a test's.
pub trait Control: Send {
    fn pause(&self, on: bool);
    fn finish(&self);
}

impl Control for Recording {
    fn pause(&self, on: bool) {
        Recording::pause(self, on);
    }

    fn finish(&self) {
        Recording::finish(self);
    }
}

pub struct Desk {
    store: Store,
    now: Now,
    /// The one being recorded, and what it sends.
    current: Option<(Box<dyn Control>, Receiver<Event>)>,
    finishing: bool,
}

impl Desk {
    pub fn new(store: Store) -> Desk {
        Desk { store, now: Now::default(), current: None, finishing: false }
    }

    /// `began`: the local time now. `start` opens the microphone; it isn't called if something is being recorded already.
    pub fn order(&mut self, order: Order, began: &str, start: impl FnOnce(Sender<Event>) -> Result<Box<dyn Control>, String>) {
        let Some((recording, _)) = &self.current else {
            if order == Order::Start {
                self.begin(began, start);
            }
            return;
        };
        // Only the last lines are still to come.
        if self.finishing {
            return;
        }
        match order {
            Order::Pause if !self.now.paused => {
                recording.pause(true);
                self.now.paused = true;
            }
            Order::Resume if self.now.paused => {
                recording.pause(false);
                self.now.paused = false;
            }
            Order::Finish => {
                recording.finish();
                self.finishing = true;
                self.quiet();
            }
            _ => {}
        }
    }

    fn begin(&mut self, began: &str, start: impl FnOnce(Sender<Event>) -> Result<Box<dyn Control>, String>) {
        self.now.problem.clear();
        let (to, events) = channel();
        // The file only once the microphone is open, so that no empty conversation is left behind.
        match start(to).and_then(|recording| Ok((self.store.begin(began)?, recording))) {
            Ok((id, recording)) => {
                self.now = Now { id, recording: true, ..Now::default() };
                self.current = Some((recording, events));
            }
            Err(e) => self.now.problem = e,
        }
    }

    /// Takes in what has happened since the last call. Called several times a second.
    pub fn poll(&mut self) {
        while let Some((_, events)) = &self.current {
            match events.try_recv() {
                Ok(Event::Line(line)) => self.add(Change::Said(line)),
                Ok(Event::Now { secs, levels, others_quiet }) => {
                    self.now.secs = secs;
                    // What was on its way as recording finished says nothing of the sound now.
                    if !self.finishing {
                        (self.now.levels, self.now.others_quiet) = (levels, others_quiet);
                    }
                }
                Ok(Event::Problem(p)) => self.now.problem = p,
                Ok(Event::Ended(secs, problem)) => {
                    self.now.secs = secs;
                    self.end();
                    if let Some(p) = problem {
                        self.now.problem = p;
                    }
                }
                Err(TryRecvError::Disconnected) => {
                    self.end();
                    self.now.problem = tr("Recording stopped unexpectedly").to_string();
                }
                Err(TryRecvError::Empty) => break,
            }
        }
    }

    /// The app can't wait for the last lines any longer.
    pub fn cut_off(&mut self) {
        if self.current.is_some() {
            self.end();
        }
    }

    pub fn now(&self) -> &Now {
        &self.now
    }

    /// Whether the microphone may be open: for the red dot. Not while paused or writing the last lines.
    pub fn listening(&self) -> bool {
        self.current.is_some() && !self.finishing && !self.now.paused
    }

    /// Whether the last lines are still to come.
    pub fn finishing(&self) -> bool {
        self.finishing
    }

    fn add(&mut self, change: Change) {
        if let Err(e) = self.store.add(&self.now.id, &change) {
            self.now.problem = e;
        }
    }

    /// No sound is heard anymore.
    fn quiet(&mut self) {
        (self.now.paused, self.now.levels, self.now.others_quiet) = (false, [0.0; 2], false);
    }

    fn end(&mut self) {
        self.add(Change::Ended(self.now.secs));
        self.current = None;
        self.finishing = false;
        self.now.recording = false;
        self.quiet();
    }
}
