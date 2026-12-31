//! Checking the microphone: how loud it hears the user, without recognizing or keeping anything.

/// What there is to tell the user.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    Waiting,
    Well,
    Nothing,
}

/// Decides from the loudness.
#[allow(dead_code)]
#[derive(Default)]
pub struct Judge {}

#[allow(dead_code)]
impl Judge {
    /// The loudness, 0 to 1 as in `audio::level`, during the last `dt` seconds.
    pub fn push(&mut self, _level: f32, _dt: f32) -> Heard {
        todo!()
    }
}

/// The microphone is open while this lives.
#[allow(dead_code)]
pub struct Meter {}

#[allow(dead_code)]
impl Meter {
    /// Opens the microphone with this id, or the system's. May take a while: not for a window's frame.
    pub fn open(_mic: Option<&str>) -> Result<Meter, String> {
        todo!()
    }

    /// How loud it is right now, 0 to 1.
    pub fn level(&self) -> f32 {
        todo!()
    }
}
