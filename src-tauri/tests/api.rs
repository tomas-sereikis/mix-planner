//! The whole backend through its request handler, on a made-up home folder with real audio files.
use mix_planner::api::{Api, Reply};
use mix_planner::play::{Kind, Part, Player, RATE};
use serde_json::{json, Value};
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
        Self(dir)
    }
    fn api(&self) -> Api {
        Api::new(self.0.clone(), self.0.join("data"), self.0.join("cache"), Kind::Pretend).unwrap()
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
        std::fs::write(&p, mix_planner::audio::Pcm { rate, data }.wav()).unwrap();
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
fn q(p: &Path) -> String {
    format!("f={}", p.to_string_lossy().replace('%', "%25").replace(' ', "%20").replace('&', "%26").replace('#', "%23"))
}
/// One channel of a track as it is heard at a speed
fn heard(p: &Path, speed: &str) -> Vec<f64> {
    let part = Part { file: p.to_string_lossy().into(), speed: speed.parse().unwrap(), at: 0.0, from: 0.0, to: None, fades: vec![] };
    Player::render(vec![part]).unwrap().iter().step_by(2).map(|v| f64::from(*v)).collect()
}
fn value(r: &Reply) -> Value {
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    serde_json::from_slice(&r.body).unwrap()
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
    let v = value(&h.api().handle("/library", "", b""));
    let t = v["tracks"].as_array().unwrap();
    assert_eq!(t.len(), 3);
    let find = |n: &str| t.iter().find(|t| t["title"] == n).unwrap_or_else(|| panic!("{n} missing in {t:?}"));
    let k = find("Known");
    assert_eq!((k["stars"].as_u64(), k["plays"].as_u64(), k["key"].as_str()), (Some(5), Some(3), Some("8m")));
    assert_eq!((k["grid"].as_f64(), k["folder"].as_str()), (Some(0.2), Some("Techno")));
    assert_eq!(find("Song")["artist"], "Artist");
    assert!(find("Song")["bpm"].is_null());
    assert!(v["note"].is_null());
}

#[test]
fn own_stars_and_hidden_tracks_are_kept_and_traktor_is_left_alone() {
    let h = Home::new();
    let f = h.track("a.wav", 44100);
    h.traktor(&f, GRID);
    let nml = h.0.join("Documents/Native Instruments/Traktor 3.11.1/collection.nml");
    let before = std::fs::read(&nml).unwrap();
    let api = h.api();
    let first = |api: &Api| value(&api.handle("/library", "", b""))["tracks"][0].clone();
    assert_eq!((first(&api)["stars"].as_u64(), first(&api)["hidden"].as_bool()), (Some(5), Some(false)));
    let mark = |v: Value| api.handle("/mark", "", v.to_string().as_bytes()).status;
    assert_eq!(mark(json!({"file": f, "stars": 2})), 200);
    assert_eq!(mark(json!({"file": f, "hidden": true})), 200);
    for bad in [json!({"file": f, "stars": 9}), json!({"file": f}), json!({"file": "/etc/hosts", "stars": 1})] {
        assert_eq!(mark(bad), 400);
    }
    let t = first(&h.api());
    assert_eq!((t["stars"].as_u64(), t["hidden"].as_bool()), (Some(2), Some(true)));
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
    let other = h.file("Tiësto - Moved.wav");
    std::fs::write(&other, mix_planner::audio::Pcm { rate: 44100, data: vec![0.1; 44100 * 20] }.wav()).unwrap();
    let api = h.api();
    let v = value(&api.handle("/library", "", b""));
    let find = |p: &Path| v["tracks"].as_array().unwrap().iter().find(|t| t["file"] == *p.to_string_lossy()).unwrap().clone();
    let t = find(&new);
    assert_eq!((t["bpm"].as_f64(), t["stars"].as_u64(), t["grid"].as_f64()), (Some(140.0), Some(5), Some(0.2)));
    assert_eq!(api.handle("/overview", &q(&new), b"").status, 200);
}

#[test]
fn a_damaged_or_missing_collection_still_shows_the_music() {
    let h = Home::new();
    let f = h.track("A - B.wav", 44100);
    let v = value(&h.api().handle("/library", "", b""));
    assert_eq!(v["tracks"].as_array().unwrap().len(), 1);
    assert!(v["note"].as_str().unwrap().contains("Traktor"));
    h.traktor(&f, "<OOPS");
    let v = value(&h.api().handle("/library", "", b""));
    assert_eq!(v["tracks"].as_array().unwrap().len(), 1);
    assert!(v["note"].is_string());
}

#[test]
fn a_missing_music_folder_is_an_error_not_a_crash() {
    let h = Home::new();
    std::fs::remove_dir_all(h.0.join("Music")).unwrap();
    let r = h.api().handle("/library", "", b"");
    assert_eq!(r.status, 400);
    assert!(String::from_utf8_lossy(&r.body).contains("MusicLibrary"));
}

#[test]
fn analysis_is_right_cached_and_correctable() {
    let h = Home::new();
    let f = h.track("a b.wav", 48000);
    h.traktor(&f, GRID);
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let v = value(&api.handle("/analysis", &q(&f), b""));
    assert_eq!(v["bpm"], 140.0);
    // The bar may be chosen anew, the beat may not move
    let beat = 60.0 / 140.0;
    let off = (v["grid"].as_f64().unwrap() - 0.2) / beat;
    assert!((off - off.round()).abs() < 1e-6, "{off}");
    assert!((v["len"].as_f64().unwrap() - 40.0).abs() < 0.01);
    assert_eq!(v["wave"].as_array().unwrap().len(), 3);
    assert_eq!(std::fs::read_dir(h.0.join("cache/waves")).unwrap().count(), 1);
    assert_eq!(value(&api.handle("/analysis", &q(&f), b"")), v);

    let fix = json!({"file": f, "grid": 0.5, "phrases": [0.5, 14.2]});
    value(&api.handle("/grid", "", fix.to_string().as_bytes()));
    // Also after the app was closed and opened again
    let again = h.api();
    value(&again.handle("/library", "", b""));
    let v = value(&again.handle("/analysis", &q(&f), b""));
    assert_eq!((v["grid"].as_f64(), v["confidence"].as_f64()), (Some(0.5), Some(1.0)));
    assert_eq!(v["phrases"], json!([0.5, 14.2]));
    assert_eq!(v["corrected"], true);
    // Undone: back to what the analysis said
    value(&again.handle("/grid", "", json!({"file": f, "grid": null}).to_string().as_bytes()));
    let v = value(&again.handle("/analysis", &q(&f), b""));
    assert!(v["corrected"].is_null() && v["grid"] != 0.5);
    let bad = json!({"file": f, "grid": "x", "phrases": []});
    assert_eq!(again.handle("/grid", "", bad.to_string().as_bytes()).status, 400);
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
        std::fs::write(&f, mix_planner::audio::Pcm { rate: 44100, data }.wav()).unwrap();
        format!("{{\"file\":{:?},\"bpm\":{bpm}}}", f.to_string_lossy())
    };
    let entries = [make("a.wav", 140.0, 50.0, true), make("b.wav", 146.0, 50.0, true), make("c.wav", 140.0, 50.0, false), make("d.wav", 140.0, 70.0, false)];
    let nml: String = entries
        .iter()
        .map(|e| {
            let v: Value = serde_json::from_str(e).unwrap();
            let f = PathBuf::from(v["file"].as_str().unwrap());
            let dir = f.parent().unwrap().to_string_lossy().replace('/', "/:") + "/:";
            format!(
                r#"<ENTRY TITLE="x"><LOCATION DIR="{dir}" FILE="{}" VOLUME="x"/><INFO PLAYTIME="60"/><TEMPO BPM="{}"/><CUE_V2 TYPE="4" START="0.0"/></ENTRY>"#,
                f.file_name().unwrap().to_string_lossy(),
                v["bpm"]
            )
        })
        .collect();
    let dir = h.0.join("Documents/Native Instruments/Traktor 3.11.1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("collection.nml"), format!(r#"<?xml version="1.0"?><NML><COLLECTION>{nml}</COLLECTION></NML>"#)).unwrap();
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let ask = || value(&api.handle("/similar", &q(&h.file("a.wav")), b""));
    let mut v = ask();
    while v["alike"].as_array().unwrap().len() < 3 {
        std::thread::sleep(std::time::Duration::from_millis(50));
        v = ask();
    }
    let order: Vec<_> = v["alike"].as_array().unwrap().iter().map(|a| a["file"].as_str().unwrap().rsplit('/').next().unwrap().to_string()).collect();
    assert_eq!(order, ["b.wav", "c.wav", "d.wav"], "the tempo does not matter, the bass and the kick do");
    assert_eq!(v["total"], 4);
}

#[test]
fn an_overview_needs_no_bpm_and_shows_where_the_bass_is() {
    let h = Home::new();
    let tone = |t: f64| (std::f64::consts::TAU * if t < 20.0 { 5000.0 } else { 60.0 } * t).sin() * 0.5;
    let data = (0..44100 * 40).flat_map(|i| [tone(f64::from(i) / 44100.0) as f32; 2]).collect();
    let f = h.file("x.wav");
    std::fs::write(&f, mix_planner::audio::Pcm { rate: 44100, data }.wav()).unwrap();
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let ready = format!("{}&ready=1", q(&f));
    assert!(value(&api.handle("/overview", &ready, b"")).is_null());
    let v = value(&api.handle("/overview", &q(&f), b""));
    assert_eq!(value(&api.handle("/overview", &ready, b"")), v);
    let low = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, v["wave"][0].as_str().unwrap()).unwrap();
    assert_eq!(low.len(), 800);
    assert!(low[..390].iter().all(|v| *v < 5) && low[410..].iter().all(|v| *v > 80));
    assert_eq!(value(&api.handle("/overview", &q(&f), b"")), v);
}

#[test]
fn a_track_of_another_rate_keeps_its_length_and_kicks() {
    let h = Home::new();
    let (a, b) = (heard(&h.track("x.wav", 48000), "1"), heard(&h.track("y.wav", 44100), "1"));
    assert_eq!((a.len(), b.len()), (RATE as usize * 40, RATE as usize * 40));
    let off = a.iter().zip(&b).map(|(x, y)| (x - y).abs()).fold(0.0, f64::max);
    assert!(off < 0.08, "{off}");
}

#[test]
fn the_player_answers_through_the_api() {
    let h = Home::new();
    let f = h.track("x.wav", 44100);
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let ask = |what: &str, v: Value| api.handle(&format!("/sound/{what}"), "", v.to_string().as_bytes());
    let part = json!({"file": f, "speed": "1.02", "at": 0, "from": 0, "to": 30, "fades": [[0, 0, 1, 1, 0], [20, 1, 1, 1, 1]]});
    let v = value(&ask("play", json!({"turn": 1, "parts": [part], "start": {"second": 12}})));
    assert!(v["playing"] == true && v["turn"] == 1 && (v["second"].as_f64().unwrap() - 12.0).abs() < 0.1, "{v}");
    assert_eq!(value(&ask("change", json!({"turn": 2, "parts": [part]})))["turn"], 2);
    assert_eq!(value(&ask("stop", json!({"turn": 3})))["playing"], false);
    for bad in ["0", "x", "NaN", "1e9"] {
        assert_eq!(ask("play", json!({"turn": 4, "parts": [{"file": f, "speed": bad, "at": 0, "from": 0}], "start": {"second": 0}})).status, 400, "{bad}");
    }
    assert_eq!(ask("warm", json!({"turn": 5, "parts": [{"file": "/etc/hosts", "speed": "1", "at": 0, "from": 0}]})).status, 400);
}

#[test]
fn another_tempo_keeps_the_key_and_the_place_of_every_kick() {
    let h = Home::new();
    // Bass at 55 Hz with a click on every beat of 140 BPM
    let (rate, beat, w) = (44100u32, 60.0 / 140.0, std::f64::consts::TAU);
    let tone = |t: f64| 0.3 * (w * 55.0 * t).sin() + if t % beat < 0.004 { 0.6 * (w * 3000.0 * t).sin() } else { 0.0 };
    let data = (0..rate * 20).flat_map(|i| [tone(f64::from(i) / f64::from(rate)) as f32; 2]).collect();
    let f = h.file("x.wav");
    std::fs::write(&f, mix_planner::audio::Pcm { rate, data }.wav()).unwrap();
    for r in [0.95, 1.03] {
        let x = heard(&f, &r.to_string());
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
    std::fs::write(&f, mix_planner::audio::Pcm { rate, data }.wav()).unwrap();
    let text = "10:0.95,40:1.08,40:1,50:1";
    let speed: mix_planner::speed::SpeedCurve = text.parse().unwrap();
    let x = heard(&f, text);
    let sr = f64::from(rate);
    assert!((x.len() as f64 / sr - speed.duration(60.0)).abs() < 0.001);
    let sum = |hz: f64, a: usize, b: usize| {
        let (s, c) = (a..b).fold((0.0, 0.0), |(s, c), i| {
            let p = w * hz * i as f64 / sr;
            (s + x[i] * p.sin(), c + x[i] * p.cos())
        });
        s.hypot(c) / (b - a) as f64
    };
    let mut worst = 0;
    for k in 5..135 {
        let at = (speed.duration(f64::from(k) * beat) * sr) as usize;
        let loudest = (at - 4000..at + 4000).step_by(44).max_by(|&i, &j| sum(3000.0, i, i + 176).total_cmp(&sum(3000.0, j, j + 176))).unwrap();
        worst = worst.max(loudest.abs_diff(at));
    }
    assert!(worst < 265, "a kick is {worst} samples off");
    let (a, b) = ((speed.duration(12.0) * sr) as usize, (speed.duration(14.0) * sr) as usize);
    assert!(sum(55.0, a, b) > 5.0 * sum(55.0 * 0.96, a, b), "the bass moved");
}

#[test]
fn files_outside_the_library_cannot_be_read() {
    let h = Home::new();
    h.track("x.wav", 44100);
    let secret = h.0.join("secret.wav");
    std::fs::copy(h.file("x.wav"), &secret).unwrap();
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let sneaky = h.file("../../../../secret.wav");
    for path in ["/analysis", "/overview", "/cover"] {
        for f in [secret.as_path(), sneaky.as_path(), Path::new("/etc/hosts"), Path::new("")] {
            assert_eq!(api.handle(path, &q(f), b"").status, 400, "{path} {}", f.display());
        }
    }
    assert_eq!(api.handle("/mix", "id=../../secret", b"").status, 400);
    assert_eq!(api.handle("/selftest", "", b"{}").status, 400);
}

#[test]
fn unreadable_audio_and_covers_answer_with_an_error() {
    let h = Home::new();
    std::fs::write(h.file("bad.flac"), b"fLaC nonsense").unwrap();
    let api = h.api();
    value(&api.handle("/library", "", b""));
    let f = q(&h.file("bad.flac"));
    assert_eq!(api.handle("/cover", &f, b"").status, 404);
    assert!(String::from_utf8_lossy(&api.handle("/analysis", &f, b"").body).contains("not known"));
}

#[test]
fn mixes_round_trip() {
    let h = Home::new();
    let api = h.api();
    let mix = json!({"id": "mix-1", "name": "Žiema ✓", "tempo": 148.5, "clips": [{"file": "a"}]});
    value(&api.handle("/mix/save", "", mix.to_string().as_bytes()));
    assert_eq!(value(&api.handle("/mixes", "", b""))[0]["name"], "Žiema ✓");
    assert_eq!(value(&api.handle("/mix", "id=mix-1", b""))["tempo"], 148.5);
    assert_eq!(api.handle("/mix/save", "", b"{broken").status, 400);
    assert!(value(&api.handle("/mix/history", "id=mix-1", b"")).is_null());
    value(&api.handle("/mix/history/save", "id=mix-1", br#"{"undo":["a"],"redo":[]}"#));
    assert_eq!(value(&h.api().handle("/mix/history", "id=mix-1", b""))["undo"][0], "a");
    assert_eq!(api.handle("/mix/history/save", "id=../x", b"{}").status, 400);
    assert_eq!(value(&api.handle("/mixes", "", b"")).as_array().unwrap().len(), 1, "history is not a mix");
    value(&api.handle("/mix/delete", "id=mix-1", b""));
    assert_eq!(value(&api.handle("/mixes", "", b"")), json!([]));
    assert_eq!(api.handle("/mix", "id=mix-1", b"").status, 400);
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
    std::fs::write(&f, mix_planner::audio::Pcm { rate: 44100, data }.wav()).unwrap();
    std::fs::write(h.file("sample.wav"), mix_planner::audio::Pcm { rate: 44100, data: vec![0.1; 44100] }.wav()).unwrap();
    let api = h.api();
    assert_eq!(value(&api.handle("/library", "", b""))["measuring"], true);
    let mut v = value(&api.handle("/measured", "", b""));
    while v["busy"] == true {
        std::thread::sleep(std::time::Duration::from_millis(50));
        v = value(&api.handle("/measured", "", b""));
    }
    let find = |v: &Value| v["tracks"].as_array().unwrap().iter().find(|t| t["file"] == *f.to_string_lossy()).unwrap().clone();
    let t = find(&v);
    assert_eq!((t["bpm"].as_f64(), t["key"].as_str()), (Some(132.0), Some("1m")));
    assert_eq!(value(&api.handle("/analysis", &q(&f), b""))["bpm"], 132.0);
    // Kept for the next time, also that a sample has none
    let v = value(&h.api().handle("/library", "", b""));
    assert_eq!((v["measuring"].as_bool(), find(&v)["bpm"].as_f64()), (Some(false), Some(132.0)));
}
