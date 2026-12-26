//! Colours and lettering.
use crate::model::{Band, KeyRelation};
use crate::planner::Shown;
use gpui::{rgb, rgba, FontWeight, Rgba};

pub const BACKGROUND: u32 = 0x0b0b0b;
pub const TEXT: u32 = 0xd6d6d6;
pub const DIM: u32 = 0x7d7d7d;
pub const DECK_A: u32 = 0x3d9bff;
pub const DECK_B: u32 = 0xff9a1f;
pub const GOOD: u32 = 0x46c46e;
pub const ENERGY: u32 = 0xe2c044;
pub const MOOD: u32 = 0xc58bff;
pub const CALM: u32 = 0x6fb4ff;
pub const BAD: u32 = 0xff5a4f;
/// The ground of lists, deeper than the panels around them
pub const WELL: u32 = 0x161616;
/// Between two panels
pub const EDGE: u32 = 0x080808;
/// The row that is chosen
pub const CHOSEN: u32 = 0x1a4a63;
/// Whatever is switched on or chosen
pub const LIT: u32 = 0x35c8f5;
/// Letters on it
pub const ON_LIT: u32 = 0x101010;
/// Letters of a button that is off
pub const QUIET: u32 = 0xa8a8a8;
pub const PLAYHEAD: u32 = 0xff3b30;

pub fn deck(j: usize) -> u32 {
    if j % 2 == 0 {
        DECK_A
    } else {
        DECK_B
    }
}
/// Colour of a key by what going to it does
pub fn key_tone(relation: KeyRelation) -> u32 {
    match relation {
        KeyRelation::Same | KeyRelation::Neighbour => GOOD,
        KeyRelation::Boost | KeyRelation::Lift => ENERGY,
        KeyRelation::Mood => MOOD,
        KeyRelation::Drop => CALM,
        KeyRelation::Clash => BAD,
    }
}
/// How each band is named and drawn; the EQ ones like their part of the waveform
pub fn band(shown: Shown) -> (&'static str, u32) {
    match shown {
        Shown::Band(Band::Volume) => ("VOLUME", 0xffe27a),
        Shown::Band(Band::Low) => ("LOW", 0x7ea6ff),
        Shown::Band(Band::Mid) => ("MID", 0xffb866),
        Shown::Band(Band::High) => ("HIGH", 0xffffff),
        Shown::Tempo => ("BPM", 0x7ee0a1),
    }
}
/// `by` 0..1 towards white; below 0 towards black
pub fn lighter(color: u32, by: f32) -> u32 {
    let part = |shift: u32| {
        let c = (color >> shift & 0xff) as f32;
        let to = if by > 0.0 { 255.0 } else { 0.0 };
        ((c + (to - c) * by.abs()).round() as u32) << shift
    };
    part(16) | part(8) | part(0)
}
/// A colour for each of these words: mostly the same one whatever the others are, and different ones while there are enough
pub fn tag_tones(tags: &[String]) -> Vec<u32> {
    const TONES: [u32; 7] = [0xff9a1f, 0x46c46e, 0xc58bff, 0xe2c044, 0xff6f91, 0x4fd1c5, 0x8fb0ff];
    let mut taken = [false; TONES.len()];
    let mut tone = |tag: &String| {
        let first = tag.to_lowercase().bytes().fold(5381usize, |h, b| (h ^ usize::from(b)).wrapping_mul(16_777_619)) >> 7;
        if taken.iter().all(|t| *t) {
            taken = [false; TONES.len()];
        }
        let i = (first..first + TONES.len()).map(|i| i % TONES.len()).find(|&i| !taken[i]).unwrap_or(0);
        taken[i] = true;
        TONES[i]
    };
    tags.iter().map(&mut tone).collect()
}
/// `alpha` 0..1
pub fn faint(color: u32, alpha: f32) -> Rgba {
    rgba(color << 8 | (alpha * 255.0).round() as u32)
}

/// 65.2 → "1:05"
pub fn clock(seconds: f64) -> String {
    let whole = seconds.max(0.0) as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

#[derive(Clone, Copy)]
pub struct Letters {
    pub size: f32,
    pub color: Rgba,
    pub weight: FontWeight,
    pub mono: bool,
}
pub fn letters(size: f32, color: u32) -> Letters {
    Letters { size, color: rgb(color), weight: FontWeight::NORMAL, mono: false }
}
impl Letters {
    pub fn semibold(self) -> Self {
        Self { weight: FontWeight::SEMIBOLD, ..self }
    }
    pub fn bold(self) -> Self {
        Self { weight: FontWeight::BOLD, ..self }
    }
    pub fn mono(self) -> Self {
        Self { mono: true, ..self }
    }
}
