//! The whole backend on a made-up home folder with real audio files.
use mix_planner::backend::{Backend, Collection, Folders};
use mix_planner::model::{Document, GridState, History, Snapshot, Step, Track};
use mix_planner::music::audio::Pcm;
use mix_planner::music::library;
use mix_planner::music::speed::{SpeedCurve, SpeedPoint};
use mix_planner::play::{Kind, Part, Player, RATE};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl Home {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!("mix-planner-test-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir_all(dir.join("Music/MusicLibrary/Techno/2026")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        std::fs::write(dir.join("data/settings.json"), r#"{ "folders": ["~/Music/MusicLibrary"] }"#).unwrap();
        Self(dir)
    }
    /// Each is the app opened anew
    fn backend(&self) -> Backend {
        let folders = Folders { home: self.0.clone(), data: self.0.join("data"), cache: self.0.join("cache") };
        Backend::new(folders, Kind::Pretend).unwrap()
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join("Music/MusicLibrary/Techno/2026").join(name)
    }
    /// Kicks at 140 BPM from 0.2 s, 40 s long
    fn track(&self, name: &str, rate: u32) -> PathBuf {
        let beat = 60.0 / 140.0;
        let sample = |i: u32| {
            let t = f64::from(i) / f64::from(rate) - 0.2;
            if t < 0.0 {
                return 0.0;
            }
            let k = t % beat;
            ((std::f64::consts::TAU * (50.0 * k + 12.0 * (1.0 - (-k * 40.0).exp()))).sin() * (-k * 12.0).exp() * 0.8) as f32
        };
        let data = (0..rate * 40).flat_map(|i| [sample(i); 2]).collect();
        let p = self.file(name);
        std::fs::write(&p, Pcm { rate, data }.wav()).unwrap();
        p
    }
    fn traktor(&self, file: &Path, extra: &str) {
        let dir = self.0.join("Documents/Native Instruments/Traktor 3.11.1");
        std::fs::create_dir_all(&dir).unwrap();
        let colons = file.parent().unwrap().to_string_lossy().replace('/', "/:") + "/:";
        let name = file.file_name().unwrap().to_string_lossy().replace('&', "&amp;");
        let xml = format!(
            r#"<?xml version="1.0"?><NML VERSION="19"><COLLECTION ENTRIES="1"><ENTRY TITLE="Known" ARTIST="Someone"><LOCATION DIR="{colons}" FILE="{name}" VOLUME="x"/><INFO KEY="8m" PLAYTIME="40" RANKING="255" PLAYCOUNT="3" IMPORT_DATE="2026/5/10"/><TEMPO BPM="140.000"/>{extra}</ENTRY></COLLECTION></NML>"#
        );
        std::fs::write(dir.join("collection.nml"), xml).unwrap();
    }
}
const GRID: &str = r#"<CUE_V2 TYPE="4" START="200.0"/>"#;
/// One channel of a track as it is heard at a speed
fn heard(p: &Path, speed: &SpeedCurve) -> Vec<f64> {
    let part = Part {
        file: p.to_string_lossy().into(),
        repeats: Default::default(),
        tempos: Default::default(),
        speed: speed.clone(),
        at: 0.0,
        from: 0.0,
        to: None,
        fades: vec![],
        gain: 1.0,
        pitch: Default::default(),
    };
    Player::render(vec![part]).unwrap().iter().step_by(2).map(|v| f64::from(*v)).collect()
}
fn analysed(backend: &Backend, t: &library::Track) -> Track {
    backend.analyse(Track::of(t).unwrap(), t.bpm.unwrap(), t.grid).unwrap().0
}

#[test]
fn library_joins_traktor_and_plain_files() {
    let h = Home::new();
    let known = h.track("Some & One - #1 100%.wav", 44100);
    h.track("Artist - Song.wav", 44100);
    std::fs::write(h.file("._junk.wav"), b"x").unwrap();
    std::fs::write(h.file("notes.txt"), b"x").unwrap();
    std::fs::write(h.file("broken.flac"), b"not audio").unwrap();
    h.traktor(&known, GRID);
    let library = h.backend().library();
    assert_eq!((library.tracks.len(), library.note), (3, None));
    let find = |n: &str| library.tracks.iter().find(|t| t.title == n).unwrap_or_else(|| panic!("{n} is missing"));
    let k = find("Known");
    assert_eq!((k.stars, k.plays, k.key.as_str(), k.grid), (5, 3, "8m", Some(0.2)));
    assert_eq!((find("Song").artist.as_str(), find("Song").bpm), ("Artist", None));
}

#[test]
fn own_stars_and_hidden_tracks_are_kept_and_traktor_is_left_alone() {
    let h = Home::new();
    let f = h.track("a.wav", 44100);
    h.traktor(&f, GRID);
    let nml = h.0.join("Documents/Native Instruments/Traktor 3.11.1/collection.nml");
    let before = std::fs::read(&nml).unwrap();
    let first = |backend: &Backend| {
        let t = backend.library().tracks.remove(0);
        (t.stars, t.hidden)
    };
    let (backend, file) = (h.backend(), f.to_string_lossy());
    assert_eq!(first(&backend), (5, false));
    backend.hide(&file, true).unwrap();
    assert_eq!(first(&backend), (5, true), "hiding leaves the stars of Traktor");
    backend.rate(&file, 2).unwrap();
    assert_eq!(first(&h.backend()), (2, true));
    assert_eq!(std::fs::read(&nml).unwrap(), before);
}

#[test]
fn a_track_moved_to_another_folder_is_still_known() {
    let h = Home::new();
    let old = h.track("Tiësto - Moved.wav", 44100);
    h.traktor(&old, GRID);
    // Moved, and its accents written the other way
    let new = h.0.join("Music/MusicLibrary/Tie\u{308}sto - Moved.wav");
    std::fs::rename(&old, &new).unwrap();
    // The same name but other music
    std::fs::write(h.file("Tiësto - Moved.wav"), Pcm { rate: 44100, data: vec![0.1; 44100 * 20] }.wav()).unwrap();
    let backend = h.backend();
    let tracks = backend.library().tracks;
    let t = tracks.iter().find(|t| t.file == *new.to_string_lossy()).unwrap();
    assert_eq!((t.bpm, t.stars, t.grid), (Some(140.0), 5, Some(0.2)));
    assert!(backend.overview(&t.file, false).unwrap().is_some());
}

#[test]
fn a_damaged_or_missing_collection_still_shows_the_music() {
    let h = Home::new();
    let f = h.track("A - B.wav", 44100);
    let library = h.backend().library();
    assert_eq!((library.tracks.len(), library.traktor, library.note), (1, Collection::Missing, None), "not everybody has Traktor");
    h.traktor(&f, "<OOPS");
    let library = h.backend().library();
    assert!(library.tracks.len() == 1 && library.traktor == Collection::Damaged && library.note.is_some());
}

#[test]
fn analysis_is_right_cached_and_correctable() {
    let h = Home::new();
    let f = h.track("a b.wav", 48000);
    h.traktor(&f, GRID);
    let backend = h.backend();
    let t = backend.library().tracks.remove(0);
    let (found, wave) = backend.analyse(Track::of(&t).unwrap(), 140.0, t.grid).unwrap();
    assert_eq!(found.bpm, 140.0);
    // The bar may be chosen anew, the beat may not move
    let off = (found.grid.unwrap() - 0.2) / (60.0 / 140.0);
    assert!((off - off.round()).abs() < 1e-6, "{off}");
    assert!((found.len - 40.0).abs() < 0.01);
    assert!(wave.bands.iter().all(|b| (b.len() as f64 / wave.fps - 40.0).abs() < 0.1));
    assert_eq!(std::fs::read_dir(h.0.join("cache/waves")).unwrap().count(), 1);
    assert_eq!(analysed(&backend, &t), found);

    let mut moved = found.clone();
    moved.shift(1.0);
    backend.save_grid(&moved).unwrap();
    assert_eq!(analysed(&h.backend(), &t), moved, "also after the app was closed and opened again");
    // Undone: back to what the analysis said
    let mut undone = moved.clone();
    GridState::of(&found).restore(&mut undone);
    backend.save_grid(&undone).unwrap();
    assert_eq!(analysed(&h.backend(), &t), found);
}

#[test]
fn an_overview_needs_no_bpm_and_shows_where_the_bass_is() {
    let h = Home::new();
    let tone = |t: f64| (std::f64::consts::TAU * if t < 20.0 { 5000.0 } else { 60.0 } * t).sin() * 0.5;
    let data = (0..44100 * 40).flat_map(|i| [tone(f64::from(i) / 44100.0) as f32; 2]).collect();
    let f = h.file("x.wav");
    std::fs::write(&f, Pcm { rate: 44100, data }.wav()).unwrap();
    let (backend, f) = (h.backend(), f.to_string_lossy());
    assert_eq!(backend.overview(&f, true).unwrap(), None);
    let bands = backend.overview(&f, false).unwrap().unwrap();
    assert_eq!(backend.overview(&f, true).unwrap().as_ref(), Some(&bands));
    let low = &bands[0];
    assert_eq!(low.len(), 800);
    assert!(low[..390].iter().all(|v| *v < 5) && low[410..].iter().all(|v| *v > 80));
}

#[test]
fn unreadable_audio_and_covers_answer_with_an_error() {
    let h = Home::new();
    std::fs::write(h.file("bad.flac"), b"fLaC nonsense").unwrap();
    let (backend, f) = (h.backend(), h.file("bad.flac"));
    let t = backend.library().tracks.remove(0);
    assert!(Track::of(&t).is_none(), "without a tempo it cannot be laid on the timeline");
    let f = f.to_string_lossy();
    assert_eq!(backend.cover(&f), None);
    assert!(backend.overview(&f, false).is_err());
}

#[test]
fn mixes_and_their_steps_are_kept() {
    let h = Home::new();
    let backend = h.backend();
    // As the first version of the app wrote them
    let old = r#"{"name":"Žiema","tempo":148.5,"maybe":["b"],"clips":[{"file":"a","title":"A","artist":"","inP":13.423992894067132,"outP":93.98308079624177,"ov":32,"swap":0.5,"inFrom":0.3,"eq":{"low":{"inFrom":0.1}},"trimmed":true}]}"#;
    let mix: Snapshot = serde_json::from_str(old).unwrap();
    let document = Document { id: "mix-1".into(), mix: Snapshot { name: "Žiema ✓".into(), ..mix.clone() } };
    let history = History { undo: vec![Step { mix, grid: None }], redo: vec![] };
    backend.save_mix(&document, &history).unwrap();
    let again = h.backend();
    let mixes = again.mixes();
    assert_eq!(mixes.len(), 1, "steps are not a mix");
    assert_eq!((mixes[0].name.as_str(), mixes[0].tracks), ("Žiema ✓", 1));
    assert_eq!(again.open_mix("mix-1").unwrap(), (document.clone(), history));
    // A mix without its steps opens all the same
    std::fs::write(h.0.join("data/mixes/history/mix-1.json"), "{broken").unwrap();
    assert_eq!(again.open_mix("mix-1").unwrap(), (document, History::default()));
    again.delete_mix("mix-1").unwrap();
    assert!(again.mixes().is_empty() && again.open_mix("mix-1").is_err());
    assert_eq!(std::fs::read_dir(h.0.join("data/mixes/deleted")).unwrap().count(), 1);
}

#[test]
fn a_track_of_another_rate_keeps_its_length_and_kicks() {
    let h = Home::new();
    let (a, b) = (heard(&h.track("x.wav", 48000), &SpeedCurve::constant(1.0)), heard(&h.track("y.wav", 44100), &SpeedCurve::constant(1.0)));
    assert_eq!((a.len(), b.len()), (RATE as usize * 40, RATE as usize * 40));
    let off = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    assert!(off < 0.08, "{off}");
}

#[test]
fn another_tempo_keeps_the_key_and_the_place_of_every_kick() {
    let h = Home::new();
    // Bass at 55 Hz with a click on every beat of 140 BPM
    let (rate, beat, w) = (44100u32, 60.0 / 140.0, std::f64::consts::TAU);
    let tone = |t: f64| 0.3 * (w * 55.0 * t).sin() + if t % beat < 0.004 { 0.6 * (w * 3000.0 * t).sin() } else { 0.0 };
    let data = (0..rate * 20).flat_map(|i| [tone(f64::from(i) / f64::from(rate)) as f32; 2]).collect();
    let f = h.file("x.wav");
    std::fs::write(&f, Pcm { rate, data }.wav()).unwrap();
    for r in [0.95, 1.03] {
        let x = heard(&f, &SpeedCurve::constant(r));
        assert!((x.len() as f64 / f64::from(rate) - 20.0 / r).abs() < 0.001);
        let sum = |hz: f64, a: usize, b: usize| {
            let (s, c) = (a..b).fold((0.0, 0.0), |(s, c), i| {
                let p = w * hz * i as f64 / f64::from(rate);
                (s + x[i] * p.sin(), c + x[i] * p.cos())
            });
            s.hypot(c) / (b - a) as f64
        };
        let (a, b) = (4 * rate as usize, 14 * rate as usize);
        assert!(sum(55.0, a, b) > 10.0 * sum(55.0 * r, a, b), "the bass moved at {r}");
        for k in 10..30 {
            let at = (f64::from(k) * beat / r * f64::from(rate)) as usize;
            let loudest = (at - 4000..at + 4000).step_by(44).max_by(|&i, &j| sum(3000.0, i, i + 176).total_cmp(&sum(3000.0, j, j + 176))).unwrap();
            assert!(loudest.abs_diff(at) < 220, "kick {k} at {r}: {} samples off", loudest as i64 - at as i64);
        }
    }
}

#[test]
fn a_changing_tempo_keeps_the_key_and_puts_every_kick_where_the_curve_says() {
    let h = Home::new();
    let (rate, beat, w) = (44100u32, 60.0 / 140.0, std::f64::consts::TAU);
    let tone = |t: f64| 0.3 * (w * 55.0 * t).sin() + if t % beat < 0.004 { 0.6 * (w * 3000.0 * t).sin() } else { 0.0 };
    let data = (0..rate * 60).flat_map(|i| [tone(f64::from(i) / f64::from(rate)) as f32; 2]).collect();
    let f = h.file("x.wav");
    std::fs::write(&f, Pcm { rate, data }.wav()).unwrap();
    let points = [(10.0, 0.95), (40.0, 1.08), (40.0, 1.0), (50.0, 1.0)];
    let speed = SpeedCurve::new(points.map(|(x, speed)| SpeedPoint { x, speed }).into());
    let x = heard(&f, &speed);
    let sr = f64::from(rate);
    assert!((x.len() as f64 / sr - speed.time_of(60.0)).abs() < 0.001);
    let sum = |hz: f64, a: usize, b: usize| {
        let (s, c) = (a..b).fold((0.0, 0.0), |(s, c), i| {
            let p = w * hz * i as f64 / sr;
            (s + x[i] * p.sin(), c + x[i] * p.cos())
        });
        s.hypot(c) / (b - a) as f64
    };
    let mut worst = 0;
    for k in 5..135 {
        let at = (speed.time_of(f64::from(k) * beat) * sr) as usize;
        let loudest = (at - 4000..at + 4000).step_by(44).max_by(|&i, &j| sum(3000.0, i, i + 176).total_cmp(&sum(3000.0, j, j + 176))).unwrap();
        worst = worst.max(loudest.abs_diff(at));
    }
    assert!(worst < 265, "a kick is {worst} samples off");
    let (a, b) = ((speed.time_of(12.0) * sr) as usize, (speed.time_of(14.0) * sr) as usize);
    assert!(sum(55.0, a, b) > 5.0 * sum(55.0 * 0.96, a, b), "the bass moved");
}

#[test]
fn tracks_with_the_same_kick_and_bass_are_alike() {
    let h = Home::new();
    // Kick on the beat; the bass either between the beats or rolling on every sixteenth
    let make = |name: &str, bpm: f64, ring: f64, rolling: bool| {
        let beat = 60.0 / bpm;
        let at = |t: f64| {
            let (k, s) = (t % beat, t % (beat / 4.0));
            let kick = (std::f64::consts::TAU * (ring * k + 8.0 * (1.0 - (-k * 50.0).exp()))).sin() * (-k * 14.0).exp();
            let on = if rolling { k > beat / 4.0 } else { k > beat / 2.0 && k < beat * 0.75 };
            0.6 * kick + if on { 0.3 * (std::f64::consts::TAU * 110.0 * t).sin() * (-s * 20.0).exp() } else { 0.0 }
        };
        let data = (0..44100 * 60).flat_map(|i| [at(f64::from(i) / 44100.0) as f32; 2]).collect();
        let f = h.file(name);
        std::fs::write(&f, Pcm { rate: 44100, data }.wav()).unwrap();
        (f, bpm)
    };
    let entries = [make("a.wav", 140.0, 50.0, true), make("b.wav", 146.0, 50.0, true), make("c.wav", 140.0, 50.0, false), make("d.wav", 140.0, 70.0, false)];
    let nml: String = entries
        .iter()
        .map(|(f, bpm)| {
            let dir = f.parent().unwrap().to_string_lossy().replace('/', "/:") + "/:";
            format!(
                r#"<ENTRY TITLE="x"><LOCATION DIR="{dir}" FILE="{}" VOLUME="x"/><INFO PLAYTIME="60"/><TEMPO BPM="{}"/><CUE_V2 TYPE="4" START="0.0"/></ENTRY>"#,
                f.file_name().unwrap().to_string_lossy(),
                bpm
            )
        })
        .collect();
    let dir = h.0.join("Documents/Native Instruments/Traktor 3.11.1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("collection.nml"), format!(r#"<?xml version="1.0"?><NML><COLLECTION>{nml}</COLLECTION></NML>"#)).unwrap();
    let backend = h.backend();
    let tracks = backend.library().tracks;
    let this = tracks.iter().find(|t| t.file.ends_with("a.wav")).unwrap();
    let ask = || backend.similar(this.clone(), tracks.clone()).unwrap().alike;
    let mut alike = ask();
    while alike.len() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        alike = ask();
    }
    let order: Vec<_> = alike.iter().map(|a| a.file.rsplit('/').next().unwrap()).collect();
    assert_eq!(order, ["b.wav", "c.wav", "d.wav"], "the tempo does not matter, the bass and the kick do");
}

#[test]
fn a_track_nobody_analysed_gets_a_tempo_and_key() {
    let h = Home::new();
    // Kicks at 132 and an A minor chord over an A in the bass
    let tone = |hz: f64, t: f64| (std::f64::consts::TAU * hz * t).sin();
    let data = (0..44100 * 40)
        .flat_map(|i| {
            let t = f64::from(i) / 44100.0;
            let beat = t % (60.0 / 132.0);
            let chord = tone(110.0, t) + tone(220.0, t) + 0.7 * tone(261.63, t) + 0.7 * tone(329.63, t) + 0.5 * tone(440.0, t);
            [(0.6 * tone(50.0, beat) * (-beat * 14.0).exp() + 0.06 * chord) as f32; 2]
        })
        .collect();
    let f = h.file("new.wav");
    std::fs::write(&f, Pcm { rate: 44100, data }.wav()).unwrap();
    std::fs::write(h.file("sample.wav"), Pcm { rate: 44100, data: vec![0.1; 44100] }.wav()).unwrap();
    let backend = h.backend();
    let library = backend.library();
    assert!(library.measuring);
    let mut found = backend.measured(library.tracks.clone());
    while found.1 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        found = backend.measured(library.tracks.clone());
    }
    let find = |tracks: &[library::Track]| tracks.iter().find(|t| t.file == f.to_string_lossy()).unwrap().clone();
    let t = find(&found.0);
    assert_eq!((t.bpm, t.key.as_str()), (Some(132.0), "1m"));
    assert_eq!(analysed(&backend, &t).bpm, 132.0);
    // Kept for the next time, also that a sample has none
    let again = h.backend().library();
    assert_eq!((again.measuring, find(&again.tracks).bpm), (false, Some(132.0)));
}
