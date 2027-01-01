//! A clip's waveform with the EQ applied, its beats, bars and numbered 32s, and the lines of the shown band.
use super::paint::Picture;
use super::places::{span, HEADER};
use super::tiles;
use crate::backend::Wave;
use crate::model::Clip;
use crate::music::repeats::{Piece, Repeats};
use crate::planner::Shown;
use crate::ui::look::{self, faint, letters};
use crate::ui::pen::Pen;
use gpui::rgb;
use std::sync::Arc;

/// Low, mid, high: colour and share of the height. Painted over each other in this order
const COLORS: [(u32, f64); 3] = [(0x2f6bff, 0.46), (0xff9a1f, 0.33), (0xf4f4f4, 0.2)];
const WHITE: u32 = 0xffffff;

/// The part of a clip on the screen
struct Strip<'a> {
    picture: &'a Picture,
    j: usize,
    clip: &'a Clip,
    repeats: Repeats,
    left: f64,
    right: f64,
    top: f64,
    height: f64,
    /// Pixels in a beat
    beat: f64,
}

impl Strip<'_> {
    /// The second of what is played of the track
    fn played(&self, x: f64) -> f64 {
        self.picture.mix.to_played(self.clip, self.picture.view.second_at(x))
    }
    fn x_of(&self, played: f64) -> f64 {
        self.picture.view.x_of(self.picture.mix.from_played(self.clip, played))
    }
    /// The track without its jumps, and a little beyond the right place, so that a line on it is there too
    fn pieces(&self, left: f64, right: f64) -> Vec<Piece> {
        self.repeats.pieces(self.played(left), self.played(right) + 1.0)
    }
}

impl Picture {
    pub(super) fn wave(&self, pen: &mut Pen, j: usize) {
        let clip = &self.mix.clips[j];
        let (left, right) = span(&self.mix, &self.view, j);
        let strip = Strip {
            picture: self,
            j,
            clip,
            repeats: clip.repeats(),
            left: left.max(0.0),
            right: right.min(self.view.width),
            top: self.lanes.top(j) + HEADER,
            height: self.lanes.lane - HEADER - 1.0,
            beat: clip.track.beat() / self.mix.rate(&clip.track) * self.view.scale,
        };
        if strip.right <= strip.left {
            return;
        }
        pen.within([strip.left, strip.top, strip.right - strip.left, strip.height], |pen| {
            strip.phrases(pen);
            if clip.track.gone {
                pen.rect([strip.left, strip.top, strip.right - strip.left, strip.height], faint(look::BAD, 0.16));
                let note = format!("Missing: {} (was at {})", clip.track.title, clip.track.file);
                pen.short(&note, strip.right - strip.left - 16.0, [strip.left + 8.0, strip.top, strip.height], letters(12.0, look::BAD).semibold());
                return;
            }
            let Some(wave) = self.waves.get(&clip.track.file) else {
                let note = if self.failed.contains(&clip.track.file) { "Could not read this file" } else { "Analysing…" };
                pen.text(note, [strip.left + 8.0, strip.top, strip.height], letters(11.0, 0x777777));
                return;
            };
            strip.bands(pen, wave);
            strip.numbers(pen);
            strip.volumes(pen);
        });
    }
}

impl Strip<'_> {
    /// Every other 32 is a little lighter
    fn phrases(&self, pen: &mut Pen) {
        let phrases = self.clip.track.phrases();
        for piece in self.pieces(self.left, self.right) {
            for (i, &line) in phrases.iter().enumerate().skip(1).step_by(2) {
                let end = phrases.get(i + 1).copied().unwrap_or(line + 32.0 * self.clip.track.beat()).min(piece.from + piece.long);
                let (from, to) = (self.x_of(piece.at(line.max(piece.from))), self.x_of(piece.at(end)).min(self.right));
                if to > from {
                    pen.rect([from, self.top, to - from, self.height], faint(WHITE, 0.055));
                }
            }
        }
    }
    /// With the lines of the beats
    fn bands(&self, pen: &mut Pen, wave: &Arc<Wave>) {
        let step = 1.0 / pen.density();
        let scroll = self.picture.view.scroll;
        // On whole pixels of the content, so that the picture does not tremble while it scrolls
        let first = ((self.left + scroll) / step).floor();
        let last = ((self.right + scroll) / step).ceil();
        let wide = tiles::WIDTH as f64;
        let mut pictures = Vec::new();
        for n in (first / wide).floor() as i64..=(last / wide).floor() as i64 {
            let picture = self.picture.tiles.borrow_mut().get((self.clip.id, Arc::as_ptr(wave) as usize, n), || self.tile(wave, n, step));
            pictures.push(picture.map(|p| (n, p)));
        }
        if let Some(pictures) = pictures.into_iter().collect::<Option<Vec<_>>>() {
            let (top, height) = ((self.top / step).floor(), self.tile_height(step) as f64);
            for (n, picture) in pictures {
                pen.image([n as f64 * wide * step - scroll, top * step, wide * step, height * step], 0.0, &picture);
            }
            return;
        }
        let (first, count) = (first * step - scroll, (last - first) as usize + 1);
        let heights = self.heights(wave, first, step, count);
        let middle = self.middle();
        for ((color, _), heights) in COLORS.into_iter().zip(&heights) {
            let x = |i: usize| first + i as f64 * step;
            let above = heights.iter().enumerate().map(|(i, h)| (x(i), middle - h));
            let below = heights.iter().enumerate().rev().map(|(i, h)| (x(i), middle + h));
            pen.fill_path(above.chain(below), rgb(color));
        }
        for (x, alpha) in self.beats(self.left, self.right) {
            pen.rect([x, self.top, step, self.height], faint(WHITE, alpha));
        }
    }
    fn middle(&self) -> f64 {
        self.top + self.height / 2.0 + 4.0
    }
    fn tile_height(&self, step: f64) -> usize {
        (self.height / step).ceil() as usize + 1
    }
    fn tile(&self, wave: &Wave, n: i64, step: f64) -> image::RgbaImage {
        let first = n as f64 * tiles::WIDTH as f64 * step - self.picture.view.scroll;
        let heights = self.heights(wave, first, step, tiles::WIDTH + 1);
        let bands: Vec<_> = COLORS.iter().zip(heights).map(|((color, _), h)| (*color, h.into_iter().map(|h| h / step).collect())).collect();
        let mut picture = tiles::paint([tiles::WIDTH, self.tile_height(step)], self.middle() / step - (self.top / step).floor(), &bands);
        for (x, alpha) in self.beats(first - step, first + tiles::WIDTH as f64 * step) {
            tiles::line(&mut picture, ((x - first) / step).round(), alpha.into());
        }
        picture
    }
    /// Half of the height of each band at so many places from one on
    fn heights(&self, wave: &Wave, first: f64, step: f64, count: usize) -> [Vec<f64>; 3] {
        let mut heights = COLORS.map(|_| Vec::with_capacity(count));
        let by_hand = 10f64.powf(self.clip.volume / 20.0);
        let (start, long) = (self.played(first), self.played(first + step) - self.played(first));
        let per_step = long * wave.fps;
        for i in 0..count {
            let from = self.repeats.heard(start + i as f64 * long) * wave.fps;
            let gains = self.picture.mix.gains(self.j, self.picture.view.second_at(first + i as f64 * step));
            for (k, band) in wave.bands.iter().enumerate() {
                heights[k].push((level(band, from, from + per_step) / 99.0).powf(1.3) * gains[k] * gains[3] * by_hand * self.height * COLORS[k].1);
            }
        }
        heights
    }
    /// Lines for beats, bars and every 8 beats between two places, as far as there is room for them: where, and how bright
    fn beats(&self, left: f64, right: f64) -> Vec<(f64, f32)> {
        let (track, beat) = (&self.clip.track, self.clip.track.beat());
        let origin = track.grid.unwrap_or(0.0);
        let mut lines = Vec::new();
        let eights = if self.beat * 8.0 >= 12.0 { track.lines(8) } else { Vec::new() };
        for piece in self.pieces(left, right) {
            let mut add = |second: f64, alpha: f32| {
                if piece.has(second) {
                    lines.push((self.x_of(piece.at(second)), alpha));
                }
            };
            if self.beat * 4.0 >= 7.0 {
                let number = |second: f64| ((second - origin) / beat).floor() as i64;
                for k in number(piece.from)..=number(piece.from + piece.long) + 1 {
                    if k % 4 == 0 || self.beat >= 9.0 {
                        add(origin + k as f64 * beat, if k % 4 == 0 { 0.26 } else { 0.1 });
                    }
                }
            }
            eights.iter().for_each(|&second| add(second, 0.42));
        }
        lines.retain(|(x, _)| (left..=right).contains(x));
        lines
    }
    fn numbers(&self, pen: &mut Pen) {
        let (phrases, pieces) = (self.clip.track.phrases(), self.pieces(self.left - 40.0, self.right));
        let lines = pieces.iter().flat_map(|piece| phrases.iter().enumerate().filter(|(_, s)| piece.has(**s)).map(|(i, &s)| (i, piece.at(s))));
        for (i, played) in lines {
            let x = self.x_of(played);
            if x < self.left - 40.0 || x > self.right {
                continue;
            }
            let half = 0.5 / pen.density();
            pen.rect([x - half, self.top, 2.0 / pen.density(), self.height], rgb(WHITE));
            if self.beat * 32.0 >= 20.0 {
                let (number, look) = ((i + 1).to_string(), letters(10.0, 0).bold());
                let width = pen.width(&number, look) + 6.0;
                pen.rect([x, self.top, width, 13.0], rgb(WHITE));
                pen.text(number, [x + 3.0, self.top, 13.0], look);
            }
        }
    }
    /// The lines of the shown band over the transitions into and out of the clip
    fn volumes(&self, pen: &mut Pen) {
        let Shown::Band(band) = self.picture.shown else { return };
        let (mix, view) = (&self.picture.mix, &self.picture.view);
        let color = look::band(self.picture.shown).1;
        for k in [self.j, self.j + 1] {
            let Some(clip) = mix.clips.get(k).filter(|c| k > 0 && c.overlap > 0.0) else { continue };
            let from = view.x_of(clip.start).max(self.left);
            let to = view.x_of(clip.start + mix.overlap_seconds(clip)).min(self.right);
            if to <= from {
                continue;
            }
            // Straight but for the swap, and where two transitions meet
            let steps = ((to - from) / 8.0).ceil() as usize;
            let swap = view.x_of(mix.swap_second(k));
            let y = |x: f64| self.picture.lanes.volume_y(self.j, mix.gains(self.j, view.second_at(x).clamp(self.clip.start, self.clip.end))[band as usize]);
            let mut places: Vec<f64> = (0..=steps).map(|i| from + (to - from) * i as f64 / steps as f64).collect();
            places.extend([swap - 0.01, swap + 0.01].iter().filter(|x| (from..=to).contains(*x)));
            places.sort_by(f64::total_cmp);
            let line: Vec<_> = places.into_iter().map(|x| (x, y(x))).collect();
            let silence = self.picture.lanes.volume_y(self.j, 0.0);
            pen.fill_path(line.iter().copied().chain([(to, silence), (from, silence)]), faint(color, 0.133));
            pen.line(line, 1.5, rgb(color));
        }
    }
}

/// Loudness between two places in a band: a mix of peak and average, or in between two frames when zoomed in
fn level(band: &[u8], from: f64, to: f64) -> f64 {
    let first = from.floor();
    let at = |i: f64| if i < 0.0 { 0.0 } else { f64::from(band.get(i as usize).copied().unwrap_or(0)) };
    if to - from < 1.0 {
        return at(first) * (1.0 - (from - first)) + at(first + 1.0) * (from - first);
    }
    let last = to.floor().max(first + 1.0);
    let part = &band[(first.max(0.0) as usize).min(band.len())..(last.max(0.0) as usize).min(band.len())];
    let (peak, sum) = part.iter().fold((0u8, 0u32), |(peak, sum), &v| (peak.max(v), sum + u32::from(v)));
    f64::from(peak) * 0.4 + f64::from(sum) / (last - first) * 0.6
}
