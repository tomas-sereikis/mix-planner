//! The sound of every track of the library, measured once and kept, and which ones are alike.
use crate::sound::{self, Sound};
use crate::{audio, beatgrid, library::Track, store};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

/// At once, so the computer stays usable while a whole library is measured
const THREADS: usize = 4;
/// A part counts as alike when it is among the nearest of all
const CLOSE: f64 = 10.0;

#[derive(Default)]
pub struct Sounds {
    known: RwLock<HashMap<String, Arc<Sound>>>,
    running: AtomicBool,
}
#[derive(Serialize)]
pub struct Alike {
    pub file: String,
    /// 1 is as far as two tracks usually are
    pub distance: f32,
    /// Kick, bass, groove and colour that are really close
    pub close: [bool; 4],
}

/// A track and where its measured sound is kept
pub type Job = (Track, PathBuf);

impl Sounds {
    fn get(&self, (track, path): &Job) -> Result<Arc<Sound>, String> {
        if let Some(s) = self.known.read().unwrap().get(&track.file) {
            return Ok(s.clone());
        }
        let kept = std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let s = Arc::new(match kept {
            Some(s) => s,
            None => {
                let s = measure(track)?;
                store::write_atomic(path, &serde_json::to_vec(&s).unwrap())?;
                s
            }
        });
        self.known.write().unwrap().insert(track.file.clone(), s.clone());
        Ok(s)
    }

    /// Measures whatever is not known yet, in the background
    pub fn measure_all(self: &Arc<Self>, jobs: Vec<Job>) {
        if self.running.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(THREADS).build() {
                // One that cannot be read is left out
                pool.install(|| jobs.par_iter().for_each(|job| drop(me.get(job))));
            }
            me.running.store(false, Ordering::SeqCst);
        });
    }
    /// Whether some are still being measured
    pub fn busy(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// All known tracks, the most alike first, and how many there are
    pub fn alike(&self, job: &Job) -> Result<Vec<Alike>, String> {
        let this = self.get(job)?;
        let known = self.known.read().unwrap();
        let all: Vec<&Sound> = known.values().map(Arc::as_ref).collect();
        let usual = sound::usual_distances(&all);
        let near: Vec<(&String, [f32; 4])> = known.iter().filter(|(f, _)| **f != job.0.file).map(|(f, s)| (f, this.distances(s))).collect();
        let limit: [f32; 4] = std::array::from_fn(|i| beatgrid::percentile(&near.iter().map(|n| n.1[i]).collect::<Vec<_>>(), CLOSE));
        let mut out: Vec<Alike> = near
            .into_iter()
            .map(|(file, d)| Alike {
                file: file.clone(),
                distance: d.iter().zip(usual).map(|(d, u)| d / u).sum::<f32>() / 4.0,
                close: std::array::from_fn(|i| d[i] <= limit[i]),
            })
            .collect();
        out.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        Ok(out)
    }
}

fn measure(t: &Track) -> Result<Sound, String> {
    let bpm = t.bpm.ok_or("This track has no BPM yet. Analyse it in Traktor first.")?;
    let x = audio::decode(Path::new(&t.file))?.mono(beatgrid::SR);
    let g = beatgrid::analyse(&x, bpm, t.grid, beatgrid::trusted(&t.file));
    sound::listen(&x, g.bpm, g.start).ok_or_else(|| "This track is too short to compare".into())
}
