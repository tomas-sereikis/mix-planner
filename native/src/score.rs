use crate::model::{Curve, Mix};
use serde::Serialize;

/// One track as the player plays it. Seconds are real time from the start of the mix
#[derive(Debug, Clone, Serialize)]
pub struct Part {
    pub file: String,
    pub speed: String,
    pub at: f64,
    /// Seconds of the track at that speed
    pub from: f64,
    pub to: f64,
    /// Second, low, mid, high, volume, with straight lines between them; two at one second make a jump
    pub fades: Vec<[f64; 5]>,
}
struct Entry {
    clip: u64,
    speed: Curve,
    part: Part,
}
/// On either side of a jump
const NEXT_TO: f64 = 1e-6;

/// The mix as it was sent to be played, and what of it is heard at any time, also while the mix is edited on
pub struct Score(Vec<Entry>);

impl Score {
    pub fn new(mix: &Mix) -> Self {
        Self((0..mix.clips.len()).map(|j| Entry::new(mix, j)).collect())
    }
    pub fn parts(&self) -> Vec<&Part> {
        self.0.iter().map(|e| &e.part).collect()
    }
    /// The parts that are heard soon after `head`, or belong to the transition into clip `selected`
    pub fn near(mix: &Mix, head: f64, selected: usize) -> Vec<Part> {
        let near = |j: usize| {
            let clip = &mix.clips[j];
            (clip.start <= head + 0.5 && clip.end > head) || j == selected || j + 1 == selected
        };
        (0..mix.clips.len()).filter(|&j| near(j)).map(|j| Entry::new(mix, j).part).collect()
    }
    /// Mix second heard at a time, as the clips lie now: an edit moves the playhead, the sound itself goes on
    pub fn second_at(&self, mix: &Mix, time: f64) -> f64 {
        let mut heard = None;
        for Entry { clip, speed, part } in &self.0 {
            let Some(clip) = mix.clips.iter().find(|c| c.id == *clip).filter(|_| time >= part.at && time < part.at + part.to - part.from) else { continue };
            let second = mix.to_mix(clip, speed.place_at(time - part.at + part.from));
            if clip.covers(second) {
                return second;
            }
            heard.get_or_insert(second.max(clip.start).min(clip.end));
        }
        heard.unwrap_or_else(|| mix.from_clock(time).max(0.0).min(mix.total()))
    }
}

impl Entry {
    fn new(mix: &Mix, j: usize) -> Self {
        let clip = &mix.clips[j];
        let speed = mix.speed_of(clip);
        let (from, to) = (speed.time_of(clip.from), speed.time_of(clip.to));
        let part = Part { file: clip.track.file.clone(), speed: speed.to_string(), at: mix.to_clock(clip.start), from, to, fades: fades(mix, j) };
        Self { clip: clip.id, speed, part }
    }
}

fn fades(mix: &Mix, j: usize) -> Vec<[f64; 5]> {
    let mut places = Vec::new();
    for k in [j, j + 1] {
        if let Some(clip) = mix.clips.get(k).filter(|c| k > 0 && c.overlap > 0.0) {
            places.extend([clip.start, mix.swap_second(k), clip.start + mix.overlap_seconds(clip)]);
        }
    }
    places.sort_by(f64::total_cmp);
    places.dedup();
    let sides = places.into_iter().flat_map(|place| [(place, place - NEXT_TO), (place, place + NEXT_TO)]);
    sides
        .filter(|&(_, second)| mix.clips[j].covers(second))
        .map(|(place, second)| {
            let [low, mid, high, volume] = mix.gains(j, second);
            [mix.to_clock(place), low, mid, high, volume]
        })
        .collect()
}
