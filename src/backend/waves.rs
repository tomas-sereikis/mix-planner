//! Grids and waveforms of tracks, worked out once and kept.
use super::{listen, Backend, Correction, ANALYSIS};
use crate::model::Track;
use crate::music::{audio, beatgrid, loudness};
use crate::store;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Raise when beats are found in another way where nobody knows them: then these tracks are analysed anew
const GRID: u32 = 3;
/// Steps of a whole track in the list
const OVERVIEW: usize = 800;
const HOP: usize = 110; // 200 frames a second

/// Low, mid and high, a byte 0..99 per frame
pub type Bands = [Vec<u8>; 3];
pub struct Wave {
    /// Frames a second
    pub fps: f64,
    pub bands: Bands,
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
        let p = self.cached("waves", &track.file, (if grid.is_none() { GRID } else { ANALYSIS }, Some(bpm.to_bits()), grid.map(f64::to_bits)));
        let hit = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Analysis>(&b).ok());
        let found = match hit {
            Some(found) if found.loudness.is_some() => found,
            Some(mut found) => {
                let _slot = self.0.heavy.take();
                found.loudness = Some(loudness::of_loud_parts(&audio::decode(Path::new(&track.file))?));
                store::write_atomic(&p, &serde_json::to_vec(&found).unwrap())?;
                found
            }
            None => {
                let _slot = self.0.heavy.take();
                let found = analyse(&track.file, bpm, grid)?;
                store::write_atomic(&p, &serde_json::to_vec(&found).unwrap())?;
                found
            }
        };
        (track.bpm, track.len, track.grid, track.phrases, track.confidence, track.corrected) =
            (found.bpm, found.len, Some(found.grid), found.phrases, Some(found.confidence), false);
        track.loudness = found.loudness.flatten();
        if let Some(Correction { grid, phrases }) = self.0.grids.lock().unwrap().get(&track.file).cloned() {
            (track.grid, track.phrases, track.confidence, track.corrected) = (Some(grid), phrases, Some(1.0), true);
        }
        Ok((track, Wave { fps: found.fps, bands: decode(&found.wave) }))
    }

    /// The track with a 32 beginning at the kick nearest to a second that was pointed at
    pub fn set_beats(&self, mut track: Track, at: f64) -> Result<Track, String> {
        let _slot = self.0.heavy.take();
        let (_, x) = listen(&track.file)?;
        track.set_one(beatgrid::beat_near(&x, track.bpm, at));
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

fn analyse(file: &str, bpm: f64, grid: Option<f64>) -> Result<Analysis, String> {
    let (pcm, x) = listen(file)?;
    let g = beatgrid::analyse(&x, bpm, grid, beatgrid::trusted(file));
    let fps = f64::from(beatgrid::SR) / HOP as f64;
    Ok(Analysis {
        bpm: g.bpm,
        grid: g.start,
        phrases: g.phrases,
        confidence: g.confidence,
        len: pcm.seconds(),
        loudness: Some(loudness::of_loud_parts(&pcm)),
        fps,
        wave: encode(&waves(&x)),
    })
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
