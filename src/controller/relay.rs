//! Passes what the microphone's thread sends on to the recognition, and tells the controller what goes by: that the
//! microphone listens, or failed, and which dictations are on their way. After the end of each it puts a mark of its
//! own, which comes back once the recognition is through with the dictation, typing and all: see `ours`.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender};

use super::Msg;
use crate::recog::Job;

#[derive(Default)]
pub(super) struct Relay {
    /// For each `Job::Abort` on its way, in order: whether it is a mark.
    marks: Mutex<VecDeque<bool>>,
}

impl Relay {
    pub(super) fn run(&self, from: Receiver<Job>, jobs: Sender<Job>, news: Sender<Msg>) {
        let mut silent = false;
        for job in from {
            let ends = matches!(job, Job::End);
            match job {
                Job::Begin(_) => silent = true,
                Job::Audio(_) if silent => {
                    silent = false;
                    _ = news.send(Msg::Heard);
                }
                Job::Error(_) => _ = news.send(Msg::MicFailed),
                // Told before it's passed on, so that nothing of its text can arrive first.
                Job::End => _ = news.send(Msg::Ended),
                Job::Abort => self.marks.lock().unwrap().push_back(false),
                _ => {}
            }
            _ = jobs.send(job);
            if ends {
                // Nothing is left to abort: it only comes back as `Outcome::Cancelled`.
                self.marks.lock().unwrap().push_back(true);
                _ = jobs.send(Job::Abort);
            }
        }
    }

    /// To be asked for each `Outcome::Cancelled`: whether a dictation is over with it.
    pub(super) fn ours(&self) -> bool {
        self.marks.lock().unwrap().pop_front() == Some(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use super::*;
    use crate::recog::{self, Outcome};

    /// Through the recognition itself, with no models: the marks come back where they belong.
    #[test]
    fn a_mark_follows_each_whole_dictation() {
        let (mic, from) = channel();
        let (jobs, to) = channel();
        let (news, told) = channel();
        let relay = Relay::default();
        for job in [
            Job::Begin("xx".into()),
            Job::Audio(vec![0.0; 160]),
            Job::Audio(vec![0.0; 160]),
            Job::End,
            // Too short, and then no microphone.
            Job::Begin("xx".into()),
            Job::Abort,
            Job::Error("none".into()),
        ] {
            mic.send(job).unwrap();
        }
        drop(mic);
        relay.run(from, jobs, news);
        let told: Vec<&str> = told.try_iter().map(|m| match m {
            Msg::Heard => "heard",
            Msg::Ended => "ended",
            Msg::MicFailed => "failed",
            _ => "?",
        }).collect();
        assert_eq!(told, ["heard", "ended", "failed"]);
        let mut outcomes = Vec::new();
        recog::run(to, |o| outcomes.push(match o {
            Outcome::Cancelled => if relay.ours() { "settled" } else { "cancelled" },
            Outcome::Problem(_) => "problem",
            _ => "?",
        }));
        assert_eq!(outcomes, ["problem", "settled", "problem", "cancelled", "problem"]);
    }
}
