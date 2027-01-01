//! Grids and waveforms of tracks, worked out once and kept.
use super::{listen, Backend, Correction, ANALYSIS};
use crate::model::Track;
use crate::music::tempos::Tempos;
use crate::music::{audio, beatgrid, changes, loudness};
use crate::store;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Raise when beats are found in another way where nobody knows them: then these tracks are analysed anew
const GRID: u32 = 3;
/// Raise when what is kept of a track means something else: an older app beside this one keeps its own
const MEANING: u32 = 2;
/// Steps of a whole track in the list
const OVERVIEW: usize = 800;
const HOP: usize = 110; // 200 frames a second

/// Low, mid and high, a byte 0..99 per frame
pub type Bands = [Vec<u8>; 3];
pub struct Wave {
    /// Frames an even second of the track
    pub fps: f64,
    pub bands: Arc<Bands>,
    /// By the seconds of the file, and the tempos that it was evened out by
    own: Arc<Bands>,
    tempos: Tempos,
}
impl Wave {
    fn new(fps: f64, own: Bands, track: &Track) -> Self {
        let own = Arc::new(own);
        Self { fps, bands: own.clone(), own, tempos: Tempos::default() }.along(track).0
    }
    /// The same by the tempos the track has now, and whether that is another one
    pub fn along(&self, track: &Track) -> (Self, bool) {
        let (fps, own, tempos) = (self.fps, self.own.clone(), track.tempos.clone());
        let same = tempos == self.tempos;
        if same || tempos.0.is_empty() {
            return (Self { fps, bands: if same { self.bands.clone() } else { own.clone() }, own, tempos }, !same);
        }
        let curve = tempos.curve(track.bpm);
        let frames: Vec<usize> = (0..(track.len * fps) as usize).map(|i| (curve.time_of(i as f64 / fps) * fps) as usize).collect();
        let bands = own.each_ref().map(|band| frames.iter().map(|&i| band.get(i).copied().unwrap_or(0)).collect());
        (Self { fps, bands: Arc::new(bands), own, tempos }, true)
    }
}

/// As it is kept in the cache; the waveform is base64
#[derive(Clone, Serialize, Deserialize)]
struct Analysis {
    bpm: f64,
    grid: f64,
    phrases: Vec<f64>,
    confidence: f64,
    len: f64,
    /// Missing in what older versions kept, null: silent
    #[serde(default)]
    loudness: Option<Option<f64>>,
    /// The seconds above are even ones by these. Missing in what older versions kept
    #[serde(default)]
    tempos: Option<Tempos>,
    fps: f64,
    wave: [String; 3],
}
#[derive(Serialize, Deserialize)]
struct Overview {
    wave: [String; 3],
}

impl Backend {
    /// The track with its grid, the user's own if it was corrected, and its waveform
    pub fn analyse(&self, mut track: Track, bpm: f64, grid: Option<f64>) -> Result<(Track, Wave), String> {
        let p = self.cached("waves", &track.file, (MEANING, if grid.is_none() { GRID } else { ANALYSIS }, Some(bpm.to_bits()), grid.map(f64::to_bits)));
        let hit = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Analysis>(&b).ok());
        let found = match hit.filter(|found| found.loudness.is_some() && found.tempos.is_some()) {
            Some(found) => found,
            None => {
                let _slot = self.0.heavy.take();
                let found = self.listen_through(&track.file, bpm, grid)?;
                store::write_atomic(&p, &serde_json::to_vec(&found).unwrap())?;
                found
            }
        };
        track.tempos = found.tempos.unwrap_or_default();
        (track.bpm, track.len, track.grid, track.phrases, track.confidence, track.corrected) =
            (found.bpm, found.len, Some(found.grid), found.phrases, Some(found.confidence), false);
        track.loudness = found.loudness.flatten();
        if let Some(Correction { grid, phrases, tempos }) = self.0.grids.lock().unwrap().get(&track.file).cloned() {
            match tempos {
                Some(tempos) => track.set_tempos(tempos),
                // Corrected before anybody knew that the tempo changes: it holds for the first part
                None if !track.tempos.0.is_empty() => {
                    if let Some(first) = phrases.first() {
                        track.set_one(*first);
                    }
                    let wave = Wave::new(found.fps, decode(&found.wave), &track);
                    return Ok((track, wave));
                }
                None => (),
            }
            (track.grid, track.phrases, track.confidence, track.corrected) = (Some(grid), phrases, Some(1.0), true);
        }
        let wave = Wave::new(found.fps, decode(&found.wave), &track);
        Ok((track, wave))
    }

    fn listen_through(&self, file: &str, bpm: f64, grid: Option<f64>) -> Result<Analysis, String> {
        let (pcm, x) = listen(file)?;
        let mut tempos = self.tempos_of(file, &x, Some(bpm).zip(grid));
        let g = match tempos.ends() {
            None => beatgrid::analyse(&x, bpm, grid, beatgrid::trusted(file)),
            // Its beats are evened out first, and then it is like any other. What others know holds for the part with their tempo
            Some((first, _)) => {
                let grid = grid.filter(|_| (bpm - first).abs() < 0.1);
                changes::grid(&x, &mut tempos, grid, beatgrid::trusted(file))
            }
        };
        let bpm = tempos.ends().map_or(g.bpm, |e| e.0);
        Ok(Analysis {
            bpm,
            grid: g.start,
            phrases: g.phrases,
            confidence: g.confidence,
            len: tempos.curve(bpm).place_at(pcm.seconds()),
            loudness: Some(loudness::of_loud_parts(&pcm)),
            fps: f64::from(beatgrid::SR) / HOP as f64,
            wave: encode(&waves(&x)),
            tempos: Some(tempos),
        })
    }

    /// The track with a 32 beginning at the kick nearest to a second that was pointed at
    pub fn set_beats(&self, mut track: Track, at: f64) -> Result<Track, String> {
        let _slot = self.0.heavy.take();
        let (_, x) = listen(&track.file)?;
        if track.tempos.0.is_empty() {
            track.set_one(beatgrid::beat_near(&x, track.bpm, at));
            return Ok(track);
        }
        // The beats are learned from the part that was pressed alone
        let (rate, places) = (f64::from(beatgrid::SR), track.tempos.places(track.bpm));
        let from = places.iter().map(|p| p.1).filter(|to| *to <= at).fold(0.0, f64::max);
        let to = places.iter().map(|p| p.0).filter(|from| *from > at).fold(track.len, f64::min);
        let even = track.tempos.even(&x, rate, track.bpm);
        let part = &even[(from * rate) as usize..((to * rate) as usize).min(even.len())];
        track.set_one(from + beatgrid::beat_near(part, track.bpm, at - from));
        Ok(track)
    }

    /// The whole track at a glance, for the list. Also for tracks without a BPM. `ready_only`: none instead of making it
    pub fn overview(&self, file: &str, ready_only: bool) -> Result<Option<Bands>, String> {
        let p = self.cached("overviews", file, ANALYSIS);
        if let Some(kept) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Overview>(&b).ok()) {
            return Ok(Some(decode(&kept.wave)));
        }
        if ready_only {
            return Ok(None);
        }
        let _slot = self.0.heavy.take();
        let bands = waves(&listen(file)?.1).map(|w| shrink(&w));
        store::write_atomic(&p, &serde_json::to_vec(&Overview { wave: encode(&bands) }).unwrap())?;
        Ok(Some(bands))
    }
}

fn encode(bands: &Bands) -> [String; 3] {
    bands.each_ref().map(|b| STANDARD.encode(b))
}
fn decode(bands: &[String; 3]) -> Bands {
    bands.each_ref().map(|b| STANDARD.decode(b).unwrap_or_default())
}

/// Loudness of the lows, mids and highs, 0..99 for every `HOP` samples
fn waves(x: &[f32]) -> Bands {
    use audio::Biquad as B;
    let rate = f64::from(beatgrid::SR);
    let steep = |f: fn(f64, f64, f64) -> B, hz: f64| [f(hz, 0.541, rate), f(hz, 1.307, rate)];
    let ([a, b], [c, d]) = (steep(B::high, 200.0), steep(B::low, 2500.0));
    let filtered = |filters: &[B]| {
        let mut y = x.to_vec();
        filters.iter().for_each(|f| f.run(&mut y));
        let r = beatgrid::rms(&y, HOP);
        let top = beatgrid::percentile(&r, 99.0) + 1e-9;
        r.iter().map(|v| ((v / top).min(1.0) * 99.0) as u8).collect()
    };
    [filtered(&steep(B::low, 200.0)), filtered(&[a, b, c, d]), filtered(&steep(B::high, 2500.0))]
}

/// The same in `OVERVIEW` steps for the whole track
fn shrink(wave: &[u8]) -> Vec<u8> {
    let step = wave.len() as f64 / OVERVIEW as f64;
    (0..OVERVIEW)
        .map(|i| {
            let from = ((i as f64 * step) as usize).min(wave.len().saturating_sub(1));
            let part = &wave[from..(((i + 1) as f64 * step) as usize).clamp(from + 1, wave.len().max(from + 1))];
            let (peak, sum) = part.iter().fold((0, 0), |(p, s), v| (p.max(u32::from(*v)), s + u32::from(*v)));
            (0.4 * f64::from(peak) + 0.6 * f64::from(sum) / part.len() as f64) as u8
        })
        .collect()
}
