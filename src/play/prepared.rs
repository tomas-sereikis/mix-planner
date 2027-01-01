//! Tracks decoded and stretched to the speed they are played at. One takes over 100 MB, so only those near the playhead are kept.
use super::mixer::Sound;
use super::score::Part;
use super::way::Way;
use super::{resample, RATE};
use crate::music::audio::{self, Way as _};
use crate::music::repeats::Repeats;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// Seconds of a piece: long enough for the whole to be ready before it ends, and made in less than a tenth of a second
const PIECE: u32 = 8;
/// Room for peaks that stretching raises and for two tracks at once; the limiter does the rest
const LEVEL: f32 = 0.8;

type Slot = Arc<OnceLock<Result<Sound, String>>>;
#[derive(Default)]
pub struct Prepared(Mutex<HashMap<String, Slot>>);

fn key(part: &Part) -> String {
    format!("{}@{:?}{:?}{:?}{:?}", part.file, part.speed, part.tempos, part.repeats.0, part.pitch.0)
}

impl Prepared {
    pub fn held(&self) -> usize {
        self.0.lock().unwrap().len()
    }
    pub fn ready(&self, part: &Part) -> Option<Sound> {
        self.0.lock().unwrap().get(&key(part))?.get()?.as_ref().ok().cloned()
    }
    /// Takes seconds the first time. Whoever asks for the same meanwhile waits for it
    pub fn get(&self, part: &Part) -> Result<Sound, String> {
        let slot = self.0.lock().unwrap().entry(key(part)).or_default().clone();
        let sound = slot.get_or_init(|| prepare(part)).clone();
        if sound.is_err() {
            // It can be tried again
            self.0.lock().unwrap().remove(&key(part));
        }
        sound
    }
    /// How long a part is when it is played to its end
    pub fn seconds(part: &Part) -> Option<f64> {
        let (pcm, frames) = audio::decode_piece(Path::new(&part.file), 0, 1).ok()?;
        let way = Way::of(part);
        Some(part.at - part.from + way.time_of(frames? as f64 / f64::from(pcm.rate) + way.repeats.more()))
    }
    /// What is heard from `second` of the score on, at once; none: only the whole of it will do
    pub fn piece(&self, part: &Part, second: f64) -> Option<Sound> {
        if let Some(whole) = self.ready(part) {
            return Some(whole);
        }
        // From a whole second, so that both rates have a frame there; a little earlier for the stretching to settle
        let way = Way::of(part);
        let from = (way.place_at((second - part.at).max(0.0) + part.from) - 0.5).max(0.0) as u32;
        let (pcm, frames) = laid_out_piece(part, &way.repeats, from)?;
        let (first, whole) = (way.time_of(from.into()), way.time_of(frames as f64 / f64::from(pcm.rate) + way.repeats.more()));
        let data = stretched(pcm, &way.later(from.into()));
        let frame = |second: f64| (second * f64::from(RATE)).round() as i64;
        Some(Sound { data: Arc::new(data), first: frame(first), total: frame(whole) })
    }
    pub fn keep_only<'a>(&self, parts: impl Iterator<Item = &'a Part>) {
        let wanted: Vec<_> = parts.map(key).collect();
        self.0.lock().unwrap().retain(|k, _| wanted.contains(k));
    }
}

fn prepare(part: &Part) -> Result<Sound, String> {
    let mut pcm = audio::decode(Path::new(&part.file))?;
    let way = Way::of(part);
    if way.repeats != Repeats::default() {
        pcm = way.repeats.lay_out(&pcm, 0.0, 0.0, pcm.seconds() + way.repeats.more());
    }
    Ok(Sound::whole(stretched(pcm, &way)))
}
/// A piece of what is played, and the frames of the whole file
fn laid_out_piece(part: &Part, repeats: &Repeats, from: u32) -> Option<(audio::Pcm, u64)> {
    let file = Path::new(&part.file);
    let (begin, end) = (f64::from(from), f64::from(from + PIECE));
    let needed = repeats.pieces(begin, end);
    if let [only] = needed[..] {
        if only.from == begin && repeats.needed(begin, end).0 == begin {
            let (pcm, frames) = audio::decode_piece(file, from, PIECE).ok()?;
            return Some((pcm, frames?));
        }
    }
    let (first, last) = repeats.needed(begin, end);
    let first = first as u32;
    let (pcm, frames) = audio::decode_piece(file, first, last.ceil() as u32 - first).ok()?;
    Some((repeats.lay_out(&pcm, first.into(), begin, end), frames?))
}
fn stretched(pcm: audio::Pcm, way: &Way) -> Vec<f32> {
    let data = resample::whole(pcm.data, pcm.rate, RATE);
    audio::Pcm { rate: RATE, data }.quieter(LEVEL).stretched(way).data
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::repeats::Repeat;
    use crate::music::speed::{SpeedCurve, SpeedPoint};
    use crate::music::tempos::{Change, Tempos};
    use crate::play::Pitch;

    /// A click every half a second, at 48 000 frames a second
    #[test]
    fn a_piece_lies_exactly_where_the_whole_has_it() {
        let file = std::env::temp_dir().join(format!("mix-planner-piece-{}.wav", std::process::id()));
        let click = |i: usize| if i % 24_000 < 480 { (i as f32 * 0.4).sin() * 0.8 } else { 0.0 };
        std::fs::write(&file, audio::Pcm { rate: 48_000, data: (0..48_000 * 60).flat_map(|i| [click(i); 2]).collect() }.wav()).unwrap();
        let curve = SpeedCurve::new([(0.0, 0.95), (60.0, 1.1)].map(|(x, speed)| SpeedPoint { x, speed }).to_vec());
        let curves = [SpeedCurve::constant(1.0), SpeedCurve::constant(1.06), curve];
        // The piece begins before one repeat and ends in the other
        let some = Repeats(vec![Repeat { from: 30.5, long: 1.0, times: 3, fade: 0.0 }, Repeat { from: 32.0, long: 4.0, times: 2, fade: 0.0 }]);
        let change = Tempos(vec![Change { from: 25.0, to: 38.0, before: 120.0, after: 132.0, beats: 28.0 }]).curve(120.0);
        let all = curves.into_iter().flat_map(|c| [(c.clone(), Repeats::default()), (c, some.clone())]);
        for (tempos, (speed, repeats)) in all.flat_map(|one| [(SpeedCurve::default(), one.clone()), (change.clone(), one)]) {
            let part = Part {
                file: file.to_string_lossy().into(),
                repeats,
                tempos,
                speed,
                at: 5.0,
                from: 0.0,
                to: None,
                fades: vec![],
                gain: 1.0,
                pitch: Default::default(),
            };
            let made = Prepared::default();
            let piece = made.piece(&part, 35.0).unwrap();
            let whole = made.get(&part).unwrap();
            assert!((piece.total - whole.total).abs() <= 1, "{} {}", piece.total, whole.total);
            // Where each click begins in the first five seconds that are heard
            let clicks = |s: &Sound| {
                let from = i64::from(RATE) * 30;
                let sound: Vec<f32> = (0..i64::from(RATE) * 5).map(|i| s.data[((from + i - s.first) * 2) as usize].abs()).collect();
                let quiet = RATE as usize / 5;
                let begins = |&i: &usize| sound[i] > 0.2 && sound[i.saturating_sub(quiet)..i].iter().all(|v| *v <= 0.2);
                (quiet..sound.len()).filter(begins).collect::<Vec<_>>()
            };
            let (a, b) = (clicks(&piece), clicks(&whole));
            assert!(a.len() >= 9 && a.len() == b.len(), "{a:?} {b:?}");
            assert!(a.iter().zip(&b).all(|(a, b)| a.abs_diff(*b) < RATE as usize / 250), "within 4 ms: {a:?} {b:?}");
        }
        let _ = std::fs::remove_file(file);
    }

    /// Beats at 120, none for a while, then at 150: held at one tempo they are all alike, and taken along they are as they were
    #[test]
    fn a_change_of_tempo_is_evened_out() {
        let file = std::env::temp_dir().join(format!("mix-planner-change-{}.wav", std::process::id()));
        let beats: Vec<f64> = (0..40).map(|k| f64::from(k) * 0.5).chain((0..50).map(|k| 30.0 + f64::from(k) * 0.4)).collect();
        std::fs::write(&file, audio::Pcm::clicks(44_100, 50.0, &beats).wav()).unwrap();
        let tempos = Tempos(vec![Change { from: 20.0, to: 30.0, before: 120.0, after: 150.0, beats: 24.0 }]).curve(120.0);
        let begins = |speed: &SpeedCurve, repeats: Repeats| {
            let file = file.to_string_lossy().into();
            let part = Part {
                file,
                repeats,
                tempos: tempos.clone(),
                speed: speed.clone(),
                pitch: Pitch::default(),
                at: 0.0,
                from: 0.0,
                to: None,
                fades: vec![],
                gain: 1.0,
            };
            let sound = Prepared::default().get(&part).unwrap();
            let loud: Vec<bool> = sound.data.iter().step_by(2).map(|y| y.abs() > 0.15).collect();
            let quiet = RATE as usize / 10;
            (0..loud.len()).filter(|&i| loud[i] && !loud[i.saturating_sub(quiet)..i].contains(&true)).map(|i| i as f64 / f64::from(RATE)).collect::<Vec<_>>()
        };
        let near = |a: f64, b: f64| (a - b).abs() < 0.012;
        let held = begins(&SpeedCurve::default(), Repeats::default());
        assert!(held.len() == 90 && held.iter().enumerate().all(|(i, t)| near(*t, (if i < 40 { i } else { i + 24 }) as f64 * 0.5)), "{held:?}");
        let along = begins(&tempos, Repeats::default());
        assert!(along.len() == 90 && along.iter().zip(&beats).all(|(a, b)| near(*a, *b)), "{along:?}");
        // A bar of the later part twice: 4 beats more, and still even
        let twice = begins(&SpeedCurve::default(), Repeats(vec![Repeat { from: 40.0, long: 2.0, times: 2, fade: 0.0 }]));
        assert!(twice.len() == 94 && twice.iter().skip(40).enumerate().all(|(i, t)| near(*t, (i + 64) as f64 * 0.5)), "{twice:?}");
        let _ = std::fs::remove_file(file);
    }

    /// Hertz of a tone, by where it goes through zero
    fn hertz(s: &Sound, from: f64) -> f64 {
        let first = (from * f64::from(RATE)) as i64 - s.first;
        let sound: Vec<f32> = (0..i64::from(RATE)).map(|i| s.data[((first + i) * 2) as usize]).collect();
        sound.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count() as f64
    }
    #[test]
    fn the_key_changes_at_its_place() {
        let file = std::env::temp_dir().join(format!("mix-planner-pitch-{}.wav", std::process::id()));
        // A tone with a click every second
        let at = |i: usize| (i as f32 / 44_100.0 * 440.0 * std::f32::consts::TAU).sin() * 0.5;
        std::fs::write(&file, audio::Pcm { rate: 44_100, data: (0..44_100 * 40).flat_map(|i| [at(i); 2]).collect() }.wav()).unwrap();
        for speed in [1.0, 1.05] {
            let pitch = Pitch(vec![(0.0, 0), (20.0, -1), (30.0, 4)]);
            let speed_curve = SpeedCurve::constant(speed);
            let part = Part {
                file: file.to_string_lossy().into(),
                repeats: Repeats::default(),
                tempos: Default::default(),
                speed: speed_curve,
                at: 0.0,
                from: 0.0,
                to: None,
                fades: vec![],
                gain: 1.0,
                pitch,
            };
            let made = Prepared::default();
            let piece = made.piece(&part, 19.0 / speed).unwrap();
            let whole = made.get(&part).unwrap();
            assert_eq!(whole.total, (40.0 / speed * f64::from(RATE)).round() as i64);
            for (second, wanted) in [(18.7, 440.0), (20.2, 415.3), (28.5, 415.3), (30.2, 554.4)] {
                let heard = hertz(&whole, second / speed);
                assert!((heard - wanted).abs() < 3.0, "{heard} instead of {wanted} at {second}");
                if second < 21.0 {
                    assert!((hertz(&piece, second / speed) - wanted).abs() < 3.0, "the piece is the same");
                }
            }
        }
        let _ = std::fs::remove_file(file);
    }
}
