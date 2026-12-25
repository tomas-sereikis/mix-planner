//! One request handler behind both the app's `mp://` scheme and the QA server.
use crate::play::{self, Player};
use crate::sounds::Sounds;
use crate::unknown::{self, Unknown};
use crate::{audio, beatgrid, library, store};
use base64::Engine;
use serde_json::{json, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, RwLock};

/// Raise when the analysis changes, so old cached results are not used
const ANALYSIS: u32 = 1;
/// The same for the measured sound
const SOUND: u32 = 1;
/// The same for a tempo and key that nobody knew
const UNKNOWN: u32 = 1;
/// Steps of a whole track in the list
const OVERVIEW: usize = 800;
const WAVE_HOP: usize = 110; // 200 frames a second

pub struct Reply {
    pub status: u16,
    pub mime: &'static str,
    pub body: Vec<u8>,
    pub cache: bool,
}

pub struct Api {
    music: PathBuf,
    home: PathBuf,
    data: PathBuf,
    cache: PathBuf,
    mixes: store::Store,
    tracks: RwLock<HashMap<String, library::Track>>,
    grids: Mutex<Value>,
    /// The user's own stars and hidden tracks, by file. Traktor's collection is never written to
    marks: Mutex<Value>,
    sounds: Arc<Sounds>,
    unknown: Arc<Unknown>,
    player: Player,
    heavy: Slots,
}

/// Decoding takes a lot of memory, so only a few run at a time
struct Slots(Mutex<usize>, Condvar);
struct Slot<'a>(&'a Slots);
impl Slots {
    fn take(&self) -> Slot<'_> {
        let mut n = self.1.wait_while(self.0.lock().unwrap(), |n| *n == 0).unwrap();
        *n -= 1;
        Slot(self)
    }
}
impl Drop for Slot<'_> {
    fn drop(&mut self) {
        *self.0 .0.lock().unwrap() += 1;
        self.0 .1.notify_one();
    }
}

fn ok(v: &Value) -> Reply {
    Reply { status: 200, mime: "application/json", body: v.to_string().into_bytes(), cache: false }
}

impl Api {
    /// `data`: mixes and grid corrections; `cache`: anything that can be rebuilt
    pub fn new(home: PathBuf, data: PathBuf, cache: PathBuf, output: play::Kind) -> Result<Self, String> {
        for d in [cache.join("covers"), cache.join("waves"), cache.join("overviews"), cache.join("sounds"), cache.join("unknown")] {
            std::fs::create_dir_all(&d).map_err(|e| format!("Cannot create {}: {e}", d.display()))?;
        }
        let mixes = store::Store::new(data.join("mixes"))?;
        let read = |f: &str| std::fs::read(data.join(f)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let music = read("settings.json").and_then(|s| s["music"].as_str().map(PathBuf::from)).unwrap_or_else(|| home.join("Music/MusicLibrary"));
        let object = |f: &str| Mutex::new(read(f).filter(Value::is_object).unwrap_or(json!({})));
        let (grids, marks) = (object("grids.json"), object("marks.json"));
        Ok(Self {
            music,
            home,
            data,
            cache,
            mixes,
            tracks: Default::default(),
            grids,
            marks,
            sounds: Default::default(),
            unknown: Default::default(),
            player: Player::new(output),
            heavy: Slots(Mutex::new(3), Condvar::new()),
        })
    }

    pub fn handle(&self, path: &str, query: &str, body: &[u8]) -> Reply {
        let q: HashMap<String, String> = query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .map(|(k, v)| (k.into(), percent_encoding::percent_decode_str(v).decode_utf8_lossy().into()))
            .collect();
        let get = |k: &str| q.get(k).map(String::as_str).unwrap_or("");
        let parsed = || serde_json::from_slice::<Value>(body).map_err(|e| e.to_string());
        let result = match path {
            "/library" => self.library(),
            "/analysis" => self.track(get("f")).and_then(|t| self.analysis(&t)).map(|v| ok(&v)),
            "/overview" => self.track(get("f")).and_then(|t| self.overview(&t, !get("ready").is_empty())).map(|v| ok(&v)),
            "/cover" => self.track(get("f")).map(|t| self.cover(&t.file)),
            "/grid" => parsed().and_then(|v| self.set_grid(&v)).map(|v| ok(&v)),
            "/measured" => Ok(ok(&self.measured())),
            "/similar" => self.track(get("f")).and_then(|t| self.similar(t)).map(|v| ok(&v)),
            "/mark" => parsed().and_then(|v| self.mark(&v)).map(|v| ok(&v)),
            "/mixes" => Ok(ok(&Value::Array(self.mixes.list()))),
            "/mix" => self.mixes.load(get("id")).map(|v| ok(&v)),
            "/mix/save" => parsed().and_then(|v| self.mixes.save(v)).map(|v| ok(&v)),
            "/mix/history" => self.mixes.history(get("id")).map(|v| ok(&v)),
            "/mix/history/save" => parsed().and_then(|v| self.mixes.save_history(get("id"), &v)).map(|v| ok(&v)),
            "/mix/delete" => self.mixes.delete(get("id")).map(|v| ok(&v)),
            _ if path.starts_with("/sound/") => parsed().and_then(|v| self.sound(&path[7..], v)),
            "/selftest" if std::env::var_os("MIXPLANNER_SELFTEST").is_some() => {
                store::write_atomic(&self.data.join("selftest.json"), body).map(|_| ok(&json!({})))
            }
            _ => Err("Not found".into()),
        };
        result.unwrap_or_else(|e| Reply { status: 400, mime: "text/plain; charset=utf-8", body: e.into_bytes(), cache: false })
    }

    fn library(&self) -> Result<Reply, String> {
        let collection = library::find_collection(&self.home);
        // Without Traktor's file the music still shows, with a note why ratings and grids are missing
        let (mut tracks, note) = match library::scan(&self.music, collection.as_deref()) {
            Ok(t) if collection.is_some() => (t, None),
            Ok(t) => (t, Some("Traktor's collection was not found".to_string())),
            Err(e) => (library::scan(&self.music, None).map_err(|_| e.clone())?, Some(e)),
        };
        let marks = self.marks.lock().unwrap();
        for t in &mut tracks {
            unknown::complete(t, &self.kept_unknown(t));
            if let Some(mark) = marks.get(&t.file) {
                t.stars = mark["stars"].as_u64().map_or(t.stars, |n| n.min(5) as u8);
                t.hidden = mark["hidden"] == true;
            }
        }
        drop(marks);
        self.unknown.measure(tracks.iter().filter(|t| !t.measured && !unknown::is_known(t)).map(|t| (t.file.clone(), self.kept_unknown(t))).collect());
        let reply = ok(
            &json!({"tracks": tracks, "measuring": self.unknown.busy(), "note": note, "folder": self.music, "selftest": std::env::var_os("MIXPLANNER_SELFTEST").is_some()}),
        );
        *self.tracks.write().unwrap() = tracks.into_iter().map(|t| (t.file.clone(), t)).collect();
        Ok(reply)
    }

    fn kept_unknown(&self, t: &library::Track) -> PathBuf {
        self.cached("unknown", &t.file, UNKNOWN)
    }
    /// The tracks whose tempo or key was worked out so far, and whether more are under way
    fn measured(&self) -> Value {
        let busy = self.unknown.busy();
        let mut tracks = self.tracks.write().unwrap();
        for t in tracks.values_mut().filter(|t| !t.measured) {
            if !unknown::is_known(t) {
                unknown::complete(t, &self.kept_unknown(t));
            }
        }
        let found: Vec<_> = tracks.values().filter(|t| t.measured).map(|t| json!({"file": t.file, "bpm": t.bpm, "key": t.key})).collect();
        json!({"tracks": found, "busy": busy})
    }

    /// Only files that are in the library can be asked for
    fn track(&self, file: &str) -> Result<library::Track, String> {
        self.tracks.read().unwrap().get(file).cloned().ok_or_else(|| "This track is not in the library".into())
    }

    fn cached(&self, kind: &str, file: &str, extra: impl Hash) -> PathBuf {
        let mut h = DefaultHasher::new();
        let modified = Path::new(file).metadata().and_then(|m| m.modified()).ok();
        (file, modified, extra).hash(&mut h);
        self.cache.join(kind).join(format!("{:016x}", h.finish()))
    }

    /// What is heard: everything about it is told as a score
    fn sound(&self, what: &str, v: Value) -> Result<Reply, String> {
        let bad = |e: serde_json::Error| format!("Bad score: {e}");
        let start = v["start"].clone();
        let request: play::Request = serde_json::from_value(v).map_err(bad)?;
        for part in &request.parts {
            self.track(&part.file)?;
        }
        let status = match what {
            "play" => self.player.play(request, serde_json::from_value(start).map_err(bad)?)?,
            "change" => self.player.change(request)?,
            "stop" => {
                self.player.stop(request.turn);
                self.player.status()
            }
            "warm" => {
                self.player.warm(request.parts);
                self.player.status()
            }
            "state" => self.player.status(),
            #[cfg(feature = "dev-server")]
            "render" => {
                let sound = Player::render(request.parts)?;
                let body = sound.iter().flat_map(|s| s.to_le_bytes()).collect();
                return Ok(Reply { status: 200, mime: "application/octet-stream", body, cache: false });
            }
            _ => return Err("Not found".into()),
        };
        Ok(ok(&json!(status)))
    }

    fn cover(&self, file: &str) -> Reply {
        let p = self.cached("covers", file, 1);
        let body = std::fs::read(&p).unwrap_or_else(|_| {
            let c = library::cover(Path::new(file)).unwrap_or_default();
            let _ = store::write_atomic(&p, &c);
            c
        });
        Reply { status: if body.is_empty() { 404 } else { 200 }, mime: "image/jpeg", body, cache: true }
    }

    fn analysis(&self, t: &library::Track) -> Result<Value, String> {
        let p = self.cached("waves", &t.file, (ANALYSIS + u32::from(t.grid.is_none()), t.bpm.map(f64::to_bits), t.grid.map(f64::to_bits)));
        let hit = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let mut v = match hit {
            Some(v) => v,
            None => {
                let _slot = self.heavy.take();
                let v = analyse(t)?;
                store::write_atomic(&p, v.to_string().as_bytes())?;
                v
            }
        };
        if let Some(fix) = self.grids.lock().unwrap().get(&t.file) {
            v["corrected"] = true.into();
            v["grid"] = fix["grid"].clone();
            v["phrases"] = fix["phrases"].clone();
            v["confidence"] = 1.into();
        }
        Ok(v)
    }

    /// The whole track at a glance, for the list. Also for tracks without a BPM. `ready_only`: null instead of making it
    fn overview(&self, t: &library::Track, ready_only: bool) -> Result<Value, String> {
        let p = self.cached("overviews", &t.file, ANALYSIS);
        if let Some(v) = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            return Ok(v);
        }
        if ready_only {
            return Ok(Value::Null);
        }
        let _slot = self.heavy.take();
        let x = audio::decode(Path::new(&t.file))?.mono(beatgrid::SR);
        let v = json!({"wave": waves(&x).map(|w| encode(shrink(&w)))});
        store::write_atomic(&p, v.to_string().as_bytes())?;
        Ok(v)
    }

    /// Tracks that sound like this one. The first time a library is measured in the background: ask again while `busy`
    fn similar(&self, t: library::Track) -> Result<Value, String> {
        let job = |t: library::Track| {
            let kept = self.cached("sounds", &t.file, (SOUND, t.bpm.map(f64::to_bits), t.grid.map(f64::to_bits)));
            (t, kept)
        };
        let jobs: Vec<_> = self.tracks.read().unwrap().values().filter(|t| t.bpm.is_some()).cloned().map(job).collect();
        let total = jobs.len();
        let this = job(t);
        self.sounds.measure_all(jobs);
        let busy = self.sounds.busy();
        Ok(json!({"alike": self.sounds.alike(&this)?, "total": total, "busy": busy}))
    }

    /// Stars given in this app, or a track never to be shown again
    fn mark(&self, v: &Value) -> Result<Value, String> {
        let file = self.track(v["file"].as_str().unwrap_or(""))?.file;
        let mut marks = self.marks.lock().unwrap();
        let mut mark = marks.get(&file).cloned().unwrap_or(json!({}));
        match (v["stars"].as_u64(), v["hidden"].as_bool()) {
            (Some(stars @ 0..=5), None) => mark["stars"] = stars.into(),
            (None, Some(hidden)) => mark["hidden"] = hidden.into(),
            _ => return Err("Bad mark".into()),
        }
        marks[file] = mark;
        store::write_atomic(&self.data.join("marks.json"), &serde_json::to_vec_pretty(&*marks).unwrap())?;
        Ok(json!({}))
    }

    /// The user's own correction of a track's 32 grid; null takes it back
    fn set_grid(&self, v: &Value) -> Result<Value, String> {
        let file = self.track(v["file"].as_str().unwrap_or(""))?.file;
        let mut g = self.grids.lock().unwrap();
        if v["grid"].is_null() {
            g.as_object_mut().map(|all| all.remove(&file));
        } else if v["grid"].is_number() && v["phrases"].as_array().is_some_and(|p| p.iter().all(Value::is_number)) {
            g[file] = json!({"grid": v["grid"], "phrases": v["phrases"]});
        } else {
            return Err("Bad grid".into());
        }
        store::write_atomic(&self.data.join("grids.json"), &serde_json::to_vec_pretty(&*g).unwrap())?;
        Ok(json!({}))
    }
}

pub fn analyse(t: &library::Track) -> Result<Value, String> {
    let bpm = t.bpm.ok_or("The tempo of this track is not known")?;
    let path = Path::new(&t.file);
    let pcm = audio::decode(path)?;
    let x = pcm.mono(beatgrid::SR);
    let g = beatgrid::analyse(&x, bpm, t.grid, beatgrid::trusted(&t.file));
    Ok(json!({
        "bpm": g.bpm, "grid": g.start, "phrases": g.phrases, "confidence": g.confidence, "len": pcm.seconds(),
        "fps": beatgrid::SR as f64 / WAVE_HOP as f64, "wave": waves(&x).map(encode),
    }))
}

fn encode(bytes: impl AsRef<[u8]>) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Loudness of the lows, mids and highs, 0..99 for every `WAVE_HOP` samples
fn waves(x: &[f32]) -> [Vec<u8>; 3] {
    use audio::Biquad as B;
    let rate = beatgrid::SR as f64;
    let steep = |f: fn(f64, f64, f64) -> B, hz: f64| [f(hz, 0.541, rate), f(hz, 1.307, rate)];
    let ([a, b], [c, d]) = (steep(B::high, 200.0), steep(B::low, 2500.0));
    let filtered = |filters: &[B]| {
        let mut y = x.to_vec();
        filters.iter().for_each(|f| f.run(&mut y));
        let r = beatgrid::rms(&y, WAVE_HOP);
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
