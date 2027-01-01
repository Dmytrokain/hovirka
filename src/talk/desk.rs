//! The one conversation that is being recorded, in the running app: follows the window's orders, writes down what is
//! said as it comes, and tells the window.

use std::sync::mpsc::Sender;

use super::record::Event;
use super::store::Store;
use super::wire::{Now, Order};

/// A recording as the desk needs it: `record::Recording`, or a test's.
pub trait Control: Send {
    fn pause(&self, on: bool);
    fn finish(&self);
}

pub struct Desk {}

impl Desk {
    pub fn new(_store: Store) -> Desk {
        todo!()
    }

    /// `began`: the local time now. `start` opens the microphone; it isn't called if something is being recorded already.
    pub fn order(&mut self, _order: Order, _began: &str, _start: impl FnOnce(Sender<Event>) -> Result<Box<dyn Control>, String>) {
        todo!()
    }

    /// Takes in what has happened since the last call. Called several times a second.
    pub fn poll(&mut self) {
        todo!()
    }

    pub fn now(&self) -> &Now {
        todo!()
    }

    /// Whether the microphone may be open: for the red dot. Not while paused or writing the last lines.
    pub fn listening(&self) -> bool {
        todo!()
    }

    /// Whether the last lines are still to come.
    pub fn finishing(&self) -> bool {
        todo!()
    }
}
