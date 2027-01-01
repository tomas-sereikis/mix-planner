//! A made-up library for computers without the music the scenarios look for: nobody's music, and Traktor's collection beside it.
use crate::desk::SET;
use mix_planner::music::audio::Pcm;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const RATE: f64 = 44_100.0;
const TEMPOS: [u32; 7] = [110, 124, 132, 138, 142, 145, 150];
/// Seconds before the first beat
const GRID: f64 = 0.5;
/// 32 beats a letter: kick, kick and hats, all of it, a break
const FORM: &str = "khaabaaahabaakk";

/// Folder, file, key, tempo: what the scenarios look for by name
const KNOWN: [(&str, &str, &str, u32); 13] = [
    ("EDM_Energy1/2026-Q4", "Andrew Rayel - Rave Angel", "12m", 150),
    ("EDM_Energy1/2026-Q4", "Nifra - Madness", "1m", 145),
    ("EDM_Energy1/2026-Q4", "Hardwell - Rave Till My Grave", "11m", 150),
    ("EDM_Energy1/2026-Q4", "Bassjackers - I Feel U Feel", "11m", 150),
    ("EDM_Energy1/2026-Q4", "Nifra - Obey The Code", "11m", 150),
    ("Techno_Peak/2025-Q2", "Faithless - Insomnia (Daxson Bootleg)", "3m", 138),
    ("Progressive/2025-Q4", "Laura Van Dam - Insomnia", "3m", 124),
    ("Trance_138/2026-Q4", "Domastic - Insomnia (Extended Mix)", "3m", 150),
    ("Trance_138/2026-Q4", "Ultra Shock - The Sound Of E (Extended Mix)", "8m", 142),
    ("Techno_Peak/2026-Q2", "Underworld - Born Slippy", "11m", 138),
    ("Techno_Peak/2026-Q2", "Underworld - Arp12", "6m", 145),
    ("House/2026-Q2", "Underworld - Two Months Off", "8m", 124),
    ("House/2026-Q2", "Somebody - Love Again", "8m", 124),
];
const FOLDERS: [&str; 5] = ["Techno_Peak", "House", "Trance_138", "EDM_Energy1", "Progressive"];
/// Every key with every tempo, and some more
const IN_A_FOLDER: usize = 240;

/// Whether the tracks of `SET` are in the library of this home folder
pub fn is_here(home: &Path) -> bool {
    let files = walkdir::WalkDir::new(home.join("Music/MusicLibrary")).into_iter().flatten();
    let names: Vec<String> = files.map(|f| f.file_name().to_string_lossy().to_lowercase()).collect();
    SET.iter().all(|words| names.iter().any(|n| n.contains(words)))
}

/// A home folder that is gone when this is dropped
pub struct Home(pub PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn make() -> Home {
    let home = Home(std::env::temp_dir().join(format!("mix-planner-home-{}", std::process::id())));
    let _ = std::fs::remove_dir_all(&home.0);
    let (sounds, library, traktor) = (home.0.join("sounds"), home.0.join("Music/MusicLibrary"), home.0.join("Documents/Native Instruments/Traktor"));
    std::fs::create_dir_all(&sounds).unwrap();
    std::fs::create_dir_all(&traktor).unwrap();
    let lengths: Vec<f64> = std::thread::scope(|s| {
        let all = TEMPOS.map(|bpm| {
            let to = sounds.join(bpm.to_string());
            s.spawn(move || {
                let sound = song(f64::from(bpm));
                std::fs::write(to, sound.wav()).unwrap();
                sound.data.len() as f64 / 2.0 / RATE
            })
        });
        all.map(|t| t.join().unwrap()).to_vec()
    });
    let mut xml = String::from(r#"<?xml version="1.0"?><NML><COLLECTION>"#);
    let mut add = |folder: &str, name: &str, key: &str, bpm: u32, year: usize| {
        let dir = library.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        // One sound under many names takes its place on the disk once
        std::fs::hard_link(sounds.join(bpm.to_string()), dir.join(format!("{name}.wav"))).unwrap();
        let (artist, title) = name.split_once(" - ").unwrap();
        let (place, length) = (dir.to_string_lossy().replace('/', "/:"), lengths[TEMPOS.iter().position(|t| *t == bpm).unwrap()]);
        write!(
            xml,
            r#"<ENTRY TITLE="{title}" ARTIST="{artist}"><LOCATION DIR="{place}/:" FILE="{name}.wav"/>
            <INFO KEY="{key}" PLAYTIME_FLOAT="{length}" PLAYCOUNT="{}" IMPORT_DATE="2026/{}/1" RELEASE_DATE="{year}/1/1"/>
            <TEMPO BPM="{bpm}"/><CUE_V2 TYPE="4" START="{}"/></ENTRY>"#,
            year % 3,
            year % 12 + 1,
            GRID * 1000.0
        )
        .unwrap();
    };
    for (folder, name, key, bpm) in KNOWN {
        add(folder, name, key, bpm, 2026);
    }
    for (f, folder) in FOLDERS.iter().enumerate() {
        for i in 0..IN_A_FOLDER {
            let key = format!("{}{}", i % 12 + 1, if i % 24 < 12 { 'm' } else { 'd' });
            let quarter = format!("{folder}/{}-Q{}", 2025 + i % 2, i / 2 % 4 + 1);
            add(&quarter, &format!("Artist {} - Track {f}{i:03}", i % 40), &key, TEMPOS[i / 24 % TEMPOS.len()], 1998 + i % 29);
        }
    }
    xml.push_str("</COLLECTION></NML>");
    std::fs::write(traktor.join("collection.nml"), xml).unwrap();
    home
}

/// One that goes over from 140 to 150 in a break
pub fn changing() -> Pcm {
    let (mut first, second) = (song_of(140.0, "khaab"), song_of(150.0, "aabak"));
    first.data.extend(second.data);
    first
}
fn song(bpm: f64) -> Pcm {
    song_of(bpm, FORM)
}
fn song_of(bpm: f64, form: &str) -> Pcm {
    let beat = 60.0 / bpm;
    let mut out = vec![0f32; ((form.len() as f64 * 32.0 * beat + GRID + 1.0) * RATE) as usize];
    let mut put = |second: f64, seconds: f64, wave: &dyn Fn(f64, usize) -> f64| {
        let from = (second * RATE).round() as usize;
        for (i, x) in out[from..].iter_mut().take((seconds * RATE) as usize).enumerate() {
            *x += wave(i as f64 / RATE, i) as f32;
        }
    };
    let turn = std::f64::consts::TAU;
    for (p, part) in form.chars().enumerate() {
        for b in 0..32 {
            let at = GRID + (p * 32 + b) as f64 * beat;
            let note = 55.0 * [1.0, 1.189, 1.335, 0.891][b / 8];
            if part == 'b' {
                put(at, beat, &|t, _| 0.12 * ((turn * note * 4.0 * t).sin() + (turn * note * 6.0 * t).sin()) * (0.3 + b as f64 / 45.0));
                continue;
            }
            put(at, 0.25, &|t, _| 0.7 * (turn * (47.0 * t + 10.0 * (1.0 - (-t * 32.0).exp()))).sin() * (-t / 0.09).exp());
            if part != 'k' {
                put(at + beat / 2.0, 0.06, &|t, i| 0.2 * ((i * 7919 % 1000) as f64 / 500.0 - 1.0) * (-t / 0.02).exp());
            }
            if part == 'a' {
                put(at + beat / 2.0, beat * 0.4, &|t, _| 0.25 * (turn * note * t).sin() * (t * 200.0).min(1.0) * (-t / 0.12).exp());
            }
        }
    }
    Pcm { rate: RATE as u32, data: out.into_iter().flat_map(|x| [x, x]).collect() }
}
