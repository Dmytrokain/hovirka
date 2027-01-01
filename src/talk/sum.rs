//! The summary of a conversation, made by the user's AI service when they ask for it. Only the text goes there.

use super::store::Talk;
use crate::cloud::Target;
use crate::tr::{fill, tr};

/// Something in the summary, and when it was said, if that is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Point {
    pub text: String,
    pub at: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    /// The side's name as the conversation has it; empty if it isn't clear.
    pub who: String,
    pub what: Point,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub short: String,
    pub agreed: Vec<Point>,
    pub todo: Vec<Task>,
    /// Who made it, as "Claude", and the local time then: shown with it wherever it goes.
    pub by: String,
    pub made: String,
}

impl Summary {
    /// As text, to copy or save. Begins with a line that says AI made it.
    pub fn text(&self) -> String {
        let at = |p: &Point| p.at.map_or_else(String::new, |s| format!(" [{}]", super::time(s)));
        let mut t = format!("{}\n{}\n", fill("Made by AI: {who}, {when}", &[("who", &self.by), ("when", &self.made)]), self.short);
        if !self.agreed.is_empty() {
            t += &format!("\n{}\n", tr("Agreed"));
            self.agreed.iter().for_each(|p| t += &format!("- {}{}\n", p.text, at(p)));
        }
        if !self.todo.is_empty() {
            t += &format!("\n{}\n", tr("To do"));
            for Task { who, what } in &self.todo {
                let who = if who.is_empty() { String::new() } else { format!("{who}: ") };
                t += &format!("- {who}{}{}\n", what.text, at(what));
            }
        }
        t
    }
}

/// What is sent: the system's part, and the user's, which has the conversation.
pub fn request(_talk: &Talk) -> (String, String) {
    todo!()
}

/// The summary from the service's text. `talk`: a time that isn't one of a line there is left out.
pub fn read(_answer: &str, _talk: &Talk) -> Result<Summary, String> {
    todo!()
}

/// Calls the service. Takes up to some minutes: not on a window's thread. `made`: the local time now.
pub fn make(_to: &Target, _talk: &Talk, _made: &str) -> Result<Summary, String> {
    todo!()
}
