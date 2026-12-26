//! Tracks decoded and stretched to the speed they are played at. One takes over 100 MB, so only those near the playhead are kept.
use super::mixer::Sound;
use super::score::Part;
use super::{resample, RATE};
use crate::music::audio;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// Room for peaks that stretching raises and for two tracks at once; the limiter does the rest
const LEVEL: f32 = 0.8;

type Slot = Arc<OnceLock<Result<Sound, String>>>;
#[derive(Default)]
pub struct Prepared(Mutex<HashMap<String, Slot>>);

fn key(part: &Part) -> String {
    format!("{}@{:?}", part.file, part.speed)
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
    /// All at the same time
    pub fn get_all(&self, parts: &[&Part]) -> Result<(), String> {
        std::thread::scope(|s| {
            let loading: Vec<_> = parts.iter().map(|p| s.spawn(|| self.get(p).map(drop))).collect();
            loading.into_iter().try_for_each(|l| l.join().unwrap_or_else(|_| Err("This track could not be prepared".into())))
        })
    }
    pub fn keep_only<'a>(&self, parts: impl Iterator<Item = &'a Part>) {
        let wanted: Vec<_> = parts.map(key).collect();
        self.0.lock().unwrap().retain(|k, _| wanted.contains(k));
    }
}

fn prepare(part: &Part) -> Result<Sound, String> {
    let pcm = audio::decode(Path::new(&part.file))?;
    let data = resample::whole(pcm.data, pcm.rate, RATE);
    Ok(Arc::new(audio::Pcm { rate: RATE, data }.quieter(LEVEL).at_speed(&part.speed).data))
}
