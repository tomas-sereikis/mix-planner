//! What the app's own Rust side is asked for. The same handler answers the app in the web view.
use crate::model::Track;
use base64::Engine;
use gpui::RenderImage;
use mix_planner::api::Api;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Clone)]
pub struct Backend(Arc<Api>);

/// Low, mid and high of a track, a byte 0..99 per frame
pub struct Wave {
    /// Frames a second
    pub fps: f64,
    pub bands: [Vec<u8>; 3],
}
#[derive(Deserialize)]
struct Analysis {
    bpm: f64,
    grid: f64,
    phrases: Vec<f64>,
    confidence: f64,
    #[serde(default)]
    corrected: bool,
    len: f64,
    fps: f64,
    wave: [String; 3],
}
#[derive(Debug, Clone, Deserialize)]
pub struct MixSummary {
    pub id: String,
    pub name: String,
    pub tracks: usize,
}
#[derive(Debug, Deserialize)]
pub struct SoundReply {
    pub playing: bool,
    pub second: f64,
    pub total: f64,
    /// Why a track further on could not be loaded; told once
    pub error: Option<String>,
}
const COVER: u32 = 48;

fn query(name: &str, value: &str) -> String {
    let encoded: String = value.bytes().map(|b| if b.is_ascii_alphanumeric() { char::from(b).to_string() } else { format!("%{b:02X}") }).collect();
    format!("{name}={encoded}")
}

impl Backend {
    pub fn new(api: Api) -> Self {
        Self(Arc::new(api))
    }
    fn call(&self, path: &str, query: &str, body: &Value) -> Result<Vec<u8>, String> {
        let body = if body.is_null() { Vec::new() } else { body.to_string().into_bytes() };
        let reply = self.0.handle(path, query, &body);
        if reply.status == 200 {
            Ok(reply.body)
        } else {
            Err(String::from_utf8_lossy(&reply.body).into_owned())
        }
    }
    pub fn ask<T: DeserializeOwned>(&self, path: &str, body: &Value) -> Result<T, String> {
        serde_json::from_slice(&self.call(path, "", body)?).map_err(|e| format!("{path}: {e}"))
    }
    pub fn mix<T: DeserializeOwned>(&self, id: &str) -> Result<T, String> {
        serde_json::from_slice(&self.call("/mix", &query("id", id), &Value::Null)?).map_err(|e| e.to_string())
    }
    /// Those with a known tempo, and what is wrong with Traktor's collection if anything
    pub fn library(&self) -> Result<(Vec<Track>, Option<String>), String> {
        #[derive(Deserialize)]
        struct Reply {
            tracks: Vec<Value>,
            note: Option<String>,
        }
        let Reply { tracks, note } = self.ask("/library", &Value::Null)?;
        Ok((tracks.into_iter().filter_map(|t| serde_json::from_value(t).ok()).collect(), note))
    }
    /// The track with its grid, and its waveform
    pub fn analyse(&self, mut track: Track) -> Result<(Track, Wave), String> {
        let found: Analysis = serde_json::from_slice(&self.call("/analysis", &query("f", &track.file), &Value::Null)?).map_err(|e| e.to_string())?;
        let decode = |text: String| base64::engine::general_purpose::STANDARD.decode(text).unwrap_or_default();
        (track.bpm, track.len, track.grid) = (found.bpm, found.len, Some(found.grid));
        (track.phrases, track.confidence, track.corrected) = (found.phrases, Some(found.confidence), found.corrected);
        Ok((track, Wave { fps: found.fps, bands: found.wave.map(decode) }))
    }
    pub fn cover(&self, file: &str) -> Option<Arc<RenderImage>> {
        let bytes = self.call("/cover", &query("f", file), &Value::Null).ok()?;
        let mut picture = image::load_from_memory(&bytes).ok()?.resize_to_fill(COVER, COVER, image::imageops::FilterType::Triangle).into_rgba8();
        // The renderer wants blue first
        picture.pixels_mut().for_each(|p| p.0.swap(0, 2));
        Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)])))
    }
}
