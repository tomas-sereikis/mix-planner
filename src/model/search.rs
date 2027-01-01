//! Which tracks of the library to offer, and in what order.
use super::{relate, KeyRelation};
use crate::music::library::Track;
use crate::music::sounds::Alike;
use crate::music::tempos::Tempos;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// Which keys go after a key
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyChoice {
    #[default]
    Matching,
    Exact,
    Smooth,
    Up,
    Down,
    Mood,
}
impl KeyChoice {
    pub fn offers(self, relation: KeyRelation) -> bool {
        use KeyRelation::*;
        match self {
            Self::Matching => matches!(relation, Same | Neighbour | Boost),
            Self::Exact => relation == Same,
            Self::Smooth => matches!(relation, Same | Neighbour),
            Self::Up => matches!(relation, Boost | Lift),
            Self::Down => relation == Drop,
            Self::Mood => relation == Mood,
        }
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortBy {
    #[default]
    Match,
    Title,
    Artist,
    Bpm,
    Key,
    Stars,
    Plays,
    Year,
    Added,
}

pub struct Criteria<'a> {
    /// None: any key
    pub key: Option<&'a str>,
    /// Tracks in any key; `key` still tells how they go with it
    pub any_key: bool,
    pub key_choice: KeyChoice,
    pub bpm: f64,
    /// Tempo distance in %, none: any tempo
    pub tolerance: Option<f64>,
    /// Looks through the whole library, whatever the key and tempo
    pub text: &'a str,
    /// Positive: that year and newer; negative: up to that year; 0: any
    pub year: i32,
    /// Unix seconds
    pub since: i64,
    /// Shows just these, whatever the key, tempo and year
    pub only: Option<&'a dyn Fn(&Track) -> bool>,
    /// Only tracks it knows, the nearest first
    pub alike: Option<&'a HashMap<String, Alike>>,
    /// Files already in the mix: after what is offered, and not among those of `only`
    pub used: HashSet<&'a str>,
    pub sort: SortBy,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Match {
    /// Of the track in the library
    pub index: usize,
    pub relation: KeyRelation,
    /// Tempo distance in %
    pub distance: f64,
}

/// Lower case without accents, so "tiesto" finds "Tiësto"
pub fn plain(text: &str) -> String {
    text.nfd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
}
/// What a search looks through
pub fn searchable(track: &Track) -> String {
    plain(&format!("{} {} {}", track.artist, track.title, track.file.rsplit('/').next().unwrap_or_default()))
}

/// `texts`: what `searchable` gives for each of the tracks
pub fn search(tracks: &[Track], texts: &[String], criteria: &Criteria) -> Vec<Match> {
    let wanted = plain(criteria.text);
    let words: Vec<&str> = wanted.split_whitespace().collect();
    let mut found = Vec::new();
    for (index, track) in tracks.iter().enumerate().filter(|(_, t)| criteria.passes(t)) {
        let relation = criteria.key.map_or(KeyRelation::Clash, |key| relate(key, &track.key));
        // One that changes its tempo goes with each of the two
        let ends = track.tempos.as_ref().and_then(Tempos::ends).map(|(first, last)| [first, last]);
        let tempos = ends.into_iter().flatten().chain(track.bpm);
        let distance = tempos.map(|bpm| (bpm - criteria.bpm).abs() / criteria.bpm * 100.0).fold(999.0, f64::min);
        let fits = if words.is_empty() { criteria.only.is_some() || criteria.fits(relation, distance) } else { words.iter().all(|w| texts[index].contains(w)) };
        if fits {
            found.push(Match { index, relation, distance });
        }
    }
    criteria.sort(tracks, &mut found);
    found
}

impl Criteria<'_> {
    fn passes(&self, track: &Track) -> bool {
        if self.alike.is_some_and(|known| !known.contains_key(&track.file)) {
            return false;
        }
        if let Some(only) = self.only {
            return only(track) && !self.used.contains(track.file.as_str());
        }
        let year = match (self.year, track.year) {
            (0, _) => true,
            (_, None) => false,
            (from, Some(year)) if from > 0 => year >= from,
            (to, Some(year)) => year <= -to,
        };
        !track.hidden && year && track.added >= self.since
    }
    fn fits(&self, relation: KeyRelation, distance: f64) -> bool {
        (self.key.is_none() || self.any_key || self.key_choice.offers(relation)) && self.tolerance.is_none_or(|most| distance <= most)
    }
    fn sort(&self, tracks: &[Track], found: &mut [Match]) {
        let of = |m: &Match| &tracks[m.index];
        // Empty ones last
        let text = |field: fn(&Track) -> &str| move |m: &Match| (field(of(m)).is_empty(), plain(field(of(m))));
        let falling = |a: f64, b: f64| b.total_cmp(&a);
        match self.sort {
            SortBy::Match => match (self.alike, self.key) {
                (Some(known), _) => found.sort_by(|a, b| known[&of(a).file].distance.total_cmp(&known[&of(b).file].distance)),
                (None, Some(_)) => found.sort_by(|a, b| (a.relation as u8).cmp(&(b.relation as u8)).then(a.distance.total_cmp(&b.distance))),
                // The order of the library
                (None, None) => (),
            },
            SortBy::Title => found.sort_by_cached_key(text(|t| &t.title)),
            SortBy::Artist => found.sort_by_cached_key(text(|t| &t.artist)),
            SortBy::Key => found.sort_by_key(|m| key_order(&of(m).key)),
            SortBy::Bpm => found.sort_by(|a, b| falling(of(a).bpm.unwrap_or(0.0), of(b).bpm.unwrap_or(0.0))),
            SortBy::Stars => found.sort_by_key(|m| Reverse(of(m).stars)),
            SortBy::Plays => found.sort_by_key(|m| Reverse(of(m).plays)),
            SortBy::Year => found.sort_by_key(|m| Reverse(of(m).year.unwrap_or(0))),
            SortBy::Added => found.sort_by_key(|m| Reverse(of(m).added)),
        }
        // Those that could come next go first; where everything is shown each has its place
        if self.sort == SortBy::Match && self.key.is_some() {
            found.sort_by_key(|m| self.used.contains(of(m).file.as_str()));
        }
    }
}
fn key_order(key: &str) -> u32 {
    let number: Option<u32> = key.trim_end_matches(['m', 'd']).parse().ok();
    number.map_or(99, |n| n * 2 + u32::from(key.ends_with('d')))
}
