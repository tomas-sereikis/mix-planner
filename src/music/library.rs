//! The tracks of a music folder: the tags of its files joined with what DJ software knows about them. Read-only.
use super::tempos::Tempos;
use super::traktor::Known;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::prelude::{Accessor, ItemKey};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub file: String,
    pub title: String,
    pub artist: String,
    pub bpm: Option<f64>,
    /// Open Key, e.g. "8m"
    pub key: String,
    pub len: f64,
    pub year: Option<i32>,
    /// Unix seconds
    pub added: i64,
    pub stars: u8,
    pub plays: u32,
    /// Traktor's beatgrid anchor, seconds
    pub grid: Option<f64>,
    /// Never to be offered again
    pub hidden: bool,
    /// Its tempo or key was not known anywhere, so this app worked it out
    pub measured: bool,
    /// How its tempo changes on the way; none: nobody has looked yet
    #[serde(default)]
    pub tempos: Option<Tempos>,
    /// Its folder cannot be reached now, e.g. the disk is not connected
    pub away: bool,
}

const AUDIO: [&str; 8] = ["flac", "mp3", "wav", "aif", "aiff", "m4a", "mp4", "aac"];

pub fn is_audio(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO.contains(&e.to_lowercase().as_str()))
}

/// Any common notation to Open Key: "8m", Camelot "8A", musical "Am" / "F#" / "Ebm"
pub fn open_key(s: &str) -> String {
    let s = s.trim();
    let (Some(last), true) = (s.chars().last(), s.is_ascii()) else { return String::new() };
    let head = &s[..s.len() - 1];
    if let Ok(n @ 1..=12) = head.parse::<i32>() {
        match last {
            'm' | 'd' => return format!("{n}{last}"),
            'A' | 'a' => return format!("{}m", (n - 8).rem_euclid(12) + 1),
            'B' | 'b' => return format!("{}d", (n - 8).rem_euclid(12) + 1),
            _ => {}
        }
    }
    let low = s.to_lowercase();
    let minor = low.ends_with("min") || (low.ends_with('m'));
    let note = low.trim_end_matches("minor").trim_end_matches("major").trim_end_matches("min").trim_end_matches("maj").trim_end_matches('m').trim();
    let pc = match note {
        "c" | "b#" => 0,
        "c#" | "db" => 1,
        "d" => 2,
        "d#" | "eb" => 3,
        "e" | "fb" => 4,
        "f" | "e#" => 5,
        "f#" | "gb" => 6,
        "g" => 7,
        "g#" | "ab" => 8,
        "a" => 9,
        "a#" | "bb" => 10,
        "b" | "cb" => 11,
        _ => return String::new(),
    };
    pitch_key(pc, minor)
}

/// Open Key of a tonic, 0 = C
pub fn pitch_key(pc: i32, minor: bool) -> String {
    let pc = if minor { (pc + 3) % 12 } else { pc };
    format!("{}{}", pc * 7 % 12 + 1, if minor { 'm' } else { 'd' })
}

pub(super) fn year(s: &str) -> Option<i32> {
    s.get(..4)?.parse().ok().filter(|y| (1900..2200).contains(y))
}

fn from_tags(path: &Path) -> Track {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    let mut t = Track { file: path.to_string_lossy().into(), title: stem.clone(), ..Default::default() };
    if let Some((a, b)) = stem.split_once(" - ") {
        (t.artist, t.title) = (a.trim().into(), b.trim().into());
    }
    if let Ok(m) = path.metadata() {
        let when = m.created().or_else(|_| m.modified());
        t.added = when.ok().and_then(|w| w.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
    }
    // A broken tag must not take the whole library down
    let Ok(Ok(file)) = std::panic::catch_unwind(|| lofty::read_from_path(path)) else { return t };
    t.len = file.properties().duration().as_secs_f64();
    let Some(tag) = file.primary_tag().or_else(|| file.first_tag()) else { return t };
    if let Some(v) = tag.title().filter(|v| !v.trim().is_empty()) {
        t.title = v.trim().into();
        t.artist = tag.artist().map(|a| a.trim().to_string()).unwrap_or_default();
    }
    let get = |k: ItemKey| tag.get_string(&k).unwrap_or("");
    t.bpm = [ItemKey::Bpm, ItemKey::IntegerBpm].into_iter().find_map(|k| get(k).trim().parse().ok()).filter(|b| *b > 30.0);
    t.key = open_key(get(ItemKey::InitialKey));
    t.year = tag.year().map(|y| y as i32).filter(|y| *y > 1900).or_else(|| year(get(ItemKey::RecordingDate)));
    t
}

/// What Traktor knows comes first, the file's own tags fill the gaps
fn merge(known: &Track, tags: Track) -> Track {
    let or = |a: &str, b: String| if a.trim().is_empty() { b } else { a.trim().to_string() };
    Track {
        title: or(&known.title, tags.title),
        artist: or(&known.artist, tags.artist),
        key: or(&known.key, tags.key),
        bpm: known.bpm.or(tags.bpm),
        year: known.year.or(tags.year),
        len: if known.len > 0.0 { known.len } else { tags.len },
        added: if known.added > 0 { known.added } else { tags.added },
        ..known.clone()
    }
}

/// Every track under a folder. What the software knows comes first
pub fn read(folder: &Path, known: &Known) -> Result<Vec<Track>, String> {
    std::fs::read_dir(folder).map_err(|e| format!("Cannot read {}: {e}", folder.display()))?;
    // The samples of an Ableton project and its older versions are no tracks
    let is_music = |e: &walkdir::DirEntry| {
        let aside = e.file_type().is_dir() && (e.file_name() == "Samples" || e.file_name() == "Backup");
        !(aside && e.path().parent().is_some_and(|p| p.join("Ableton Project Info").is_dir()))
    };
    let files: Vec<PathBuf> = walkdir::WalkDir::new(folder)
        .into_iter()
        .filter_entry(is_music)
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && !e.file_name().to_string_lossy().starts_with("._") && is_audio(e.path()))
        .map(walkdir::DirEntry::into_path)
        .collect();
    let track = |p: &PathBuf| {
        let mut t = match known.at(p) {
            Some(k) if k.bpm.is_some() && !k.key.is_empty() && !k.title.is_empty() && k.len > 0.0 => k.clone(),
            Some(k) => merge(k, from_tags(p)),
            None => {
                let f = from_tags(p);
                match known.elsewhere(&f) {
                    Some(k) => merge(k, f),
                    None => f,
                }
            }
        };
        t.file = p.to_string_lossy().into();
        t
    };
    Ok(files.par_iter().map(track).collect())
}

/// Embedded artwork as a 128 px JPEG
pub fn cover(path: &Path) -> Option<Vec<u8>> {
    let file = std::panic::catch_unwind(|| lofty::read_from_path(path)).ok()?.ok()?;
    let picture = file.tags().iter().flat_map(|t| t.pictures()).next()?;
    let img = image::load_from_memory(picture.data()).ok()?.resize_to_fill(128, 128, image::imageops::FilterType::Triangle);
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::from(img.to_rgb8()).write_to(&mut out, image::ImageFormat::Jpeg).ok()?;
    Some(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        for (a, b) in [
            ("8m", "8m"),
            ("12d", "12d"),
            ("8A", "1m"),
            ("8B", "1d"),
            ("1A", "6m"),
            ("Am", "1m"),
            ("C", "1d"),
            ("F#m", "4m"),
            ("Ebm", "7m"),
            ("G", "2d"),
            ("", ""),
            ("13m", ""),
            ("Off", ""),
            ("A min", "1m"),
        ] {
            assert_eq!(open_key(a), b, "{a}");
        }
    }
}
