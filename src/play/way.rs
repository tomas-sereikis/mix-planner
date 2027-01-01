//! How a part goes through its file: what is heard at which time, with its repeats, its own tempos and those of the mix.
use super::score::{Part, Pitch};
use crate::music::audio;
use crate::music::repeats::Repeats;
use crate::music::speed::SpeedCurve;

/// Its places are seconds of the file with the repeats laid out, its times those at the speed of the mix
pub struct Way<'a> {
    part: &'a Part,
    /// The repeats in the seconds of the file
    pub repeats: Repeats,
    /// It is gone through from here on, and when that is
    from: f64,
    began: f64,
}

impl<'a> Way<'a> {
    pub fn of(part: &'a Part) -> Self {
        Self { part, repeats: part.repeats.counted(|second| part.tempos.time_of(second)), from: 0.0, began: 0.0 }
    }
    /// The same for the sound from a second on
    pub fn later(self, from: f64) -> Self {
        let began = audio::Way::time_of(&self, from);
        Self { from, began, ..self }
    }
    /// One tempo of its own, and so even seconds are those of the file
    fn is_even(&self) -> bool {
        self.part.tempos == SpeedCurve::default()
    }
}
impl audio::Way for Way<'_> {
    fn place_at(&self, time: f64) -> f64 {
        let Part { repeats, tempos, speed, .. } = self.part;
        let played = speed.place_at(time + self.began);
        (if self.is_even() { played } else { repeats.played_by(&self.repeats, |second| tempos.time_of(second), played) }) - self.from
    }
    fn time_of(&self, place: f64) -> f64 {
        let Part { repeats, tempos, speed, .. } = self.part;
        let place = place + self.from;
        speed.time_of(if self.is_even() { place } else { self.repeats.played_by(repeats, |second| tempos.place_at(second), place) }) - self.began
    }
    fn only_speed(&self) -> Option<f64> {
        let Pitch(turns) = &self.part.pitch;
        self.part.speed.as_constant().filter(|_| turns.is_empty() && self.is_even())
    }
    fn semitones(&self, time: f64) -> i32 {
        self.part.pitch.at(self.part.speed.place_at(time + self.began))
    }
}
