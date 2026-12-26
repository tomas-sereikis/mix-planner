//! The track list: Traktor's collection joined with the tags of every file in the music folder. Read-only.
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::prelude::{Accessor, ItemKey};
use rayon::prelude::*;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use unicode_normalization::UnicodeNormalization;

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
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
    pub folder: String,
    pub stars: u8,
    pub plays: u32,
    /// Traktor's beatgrid anchor, seconds
    pub grid: Option<f64>,
    /// Never to be offered again
    pub hidden: bool,
    /// Its tempo or key was not known anywhere, so this app worked it out
    pub measured: bool,
}

const AUDIO: [&str; 8] = ["flac", "mp3", "wav", "aif", "aiff", "m4a", "mp4", "aac"];

pub fn is_audio(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| AUDIO.contains(&e.to_lowercase().as_str()))
}

/// Traktor's newest collection under ~/Documents/Native Instruments
pub fn find_collection(home: &Path) -> Option<PathBuf> {
    std::fs::read_dir(home.join("Documents/Native Instruments"))
        .ok()?
        .flatten()
        .map(|d| d.path().join("collection.nml"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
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

/// Days since 1970 of a civil date
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let yoe = y.rem_euclid(400);
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn year(s: &str) -> Option<i32> {
    s.get(..4)?.parse().ok().filter(|y| (1900..2200).contains(y))
}

/// Everything Traktor knows, by path
pub fn parse_collection(xml: &str) -> Result<HashMap<PathBuf, Track>, String> {
    let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(xml, options).map_err(|e| e.to_string())?;
    let collection = doc.descendants().find(|n| n.has_tag_name("COLLECTION")).ok_or("no COLLECTION in the file")?;
    let mut out = HashMap::new();
    for e in collection.children().filter(|n| n.has_tag_name("ENTRY")) {
        let child = |name| e.children().find(|n| n.has_tag_name(name));
        let Some(loc) = child("LOCATION") else { continue };
        let dir = loc.attribute("DIR").unwrap_or("").replace("/:", "/");
        let mut path = PathBuf::from(format!("{dir}{}", loc.attribute("FILE").unwrap_or("").replace("//", ":")));
        let volume = loc.attribute("VOLUME").unwrap_or("");
        if !path.exists() && !volume.is_empty() {
            let external = PathBuf::from(format!("/Volumes/{volume}{}", path.display()));
            if external.exists() {
                path = external;
            }
        }
        let info = |name| child("INFO").and_then(|n| n.attribute(name)).unwrap_or("");
        let key = Some(open_key(info("KEY"))).filter(|k| !k.is_empty()).or_else(|| {
            let v: i32 = child("MUSICAL_KEY")?.attribute("VALUE")?.parse().ok()?;
            (0..24).contains(&v).then(|| pitch_key(v % 12, v >= 12))
        });
        let added: Vec<i64> = info("IMPORT_DATE").split('/').filter_map(|v| v.parse().ok()).collect();
        let grid =
            e.children().filter(|n| n.has_tag_name("CUE_V2") && n.attribute("TYPE") == Some("4")).find_map(|n| n.attribute("START")?.parse::<f64>().ok());
        out.insert(
            path.clone(),
            Track {
                file: path.to_string_lossy().into(),
                title: e.attribute("TITLE").unwrap_or("").into(),
                artist: e.attribute("ARTIST").unwrap_or("").into(),
                bpm: child("TEMPO").and_then(|n| n.attribute("BPM")?.parse().ok()).filter(|b| *b > 30.0),
                key: key.unwrap_or_default(),
                len: info("PLAYTIME_FLOAT").parse().or_else(|_| info("PLAYTIME").parse()).unwrap_or(0.0),
                year: year(info("RELEASE_DATE")),
                added: if let [y, m, d] = added[..] { days(y, m, d) * 86400 } else { 0 },
                folder: String::new(),
                stars: (info("RANKING").parse::<f64>().unwrap_or(0.0) / 51.0).round().min(5.0) as u8,
                plays: info("PLAYCOUNT").parse().unwrap_or(0),
                grid: grid.map(|g| g / 1000.0),
                hidden: false,
                measured: false,
            },
        );
    }
    Ok(out)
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

/// The same name however its accents and capitals are written
fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).nfc().collect::<String>().to_lowercase()
}

/// A file moved to another folder, where Traktor still knows it at the old place: the same name and length
fn moved<'a>(names: &HashMap<String, Vec<&'a Track>>, file: &Track) -> Option<&'a Track> {
    let same = names.get(&file_name(&file.file))?.iter().filter(|k| (k.len - file.len).abs() < 1.5);
    same.copied().max_by_key(|k| (k.plays, k.stars, k.added))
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

pub fn scan(folder: &Path, collection: Option<&Path>) -> Result<Vec<Track>, String> {
    std::fs::read_dir(folder).map_err(|e| format!("Cannot read {}: {e}", folder.display()))?;
    let traktor = match collection {
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("Cannot read Traktor's collection: {e}")).and_then(|x| parse_collection(&x))?,
        None => HashMap::new(),
    };
    let mut names: HashMap<String, Vec<&Track>> = HashMap::new();
    for t in traktor.values().filter(|t| t.bpm.is_some()) {
        names.entry(file_name(&t.file)).or_default().push(t);
    }
    let files: Vec<PathBuf> = walkdir::WalkDir::new(folder)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file() && !e.file_name().to_string_lossy().starts_with("._") && is_audio(e.path()))
        .map(|e| e.into_path())
        .collect();
    let mut tracks: Vec<Track> = files
        .par_iter()
        .map(|p| {
            let mut t = match traktor.get(p) {
                Some(k) if k.bpm.is_some() && !k.key.is_empty() && !k.title.is_empty() && k.len > 0.0 => k.clone(),
                Some(k) => merge(k, from_tags(p)),
                None => {
                    let f = from_tags(p);
                    match moved(&names, &f) {
                        Some(k) => merge(k, f),
                        None => f,
                    }
                }
            };
            t.file = p.to_string_lossy().into();
            let rel = p.strip_prefix(folder).unwrap_or(p);
            t.folder = if rel.components().count() > 1 { rel.components().next().unwrap().as_os_str().to_string_lossy().into() } else { String::new() };
            t
        })
        .collect();
    tracks.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.file.cmp(&b.file)));
    Ok(tracks)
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

    #[test]
    fn dates() {
        assert_eq!(days(1970, 1, 1), 0);
        assert_eq!(days(2026, 12, 25), 20812);
    }

    #[test]
    fn collection_entry() {
        let x = r#"<?xml version="1.0"?><NML><COLLECTION><ENTRY TITLE="A &amp; B" ARTIST="X"><LOCATION DIR="/:Users/:me/:Music/:" FILE="a.flac" VOLUME="Mac"/>
          <INFO KEY="8m" PLAYTIME="200" PLAYTIME_FLOAT="199.5" RANKING="204" PLAYCOUNT="7" IMPORT_DATE="2026/5/10" RELEASE_DATE="2025/1/1"/>
          <TEMPO BPM="149.999"/><CUE_V2 TYPE="0" START="5"/><CUE_V2 NAME="AutoGrid" TYPE="4" START="799.6"/></ENTRY></COLLECTION></NML>"#;
        let c = parse_collection(x).unwrap();
        let t = &c[Path::new("/Users/me/Music/a.flac")];
        assert_eq!((t.title.as_str(), t.stars, t.plays, t.year, t.key.as_str()), ("A & B", 4, 7, Some(2025), "8m"));
        assert_eq!(t.added, days(2026, 5, 10) * 86400);
        assert!((t.grid.unwrap() - 0.7996).abs() < 1e-9);
    }
}
