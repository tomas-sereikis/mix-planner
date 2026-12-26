//! Traktor's collection file. Another DJ program would be a module like this one, giving the same `Known`.
use super::library::{open_key, pitch_key, year, Track};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// What DJ software knows about tracks: grids, ratings, plays
#[derive(Default)]
pub struct Known {
    tracks: HashMap<PathBuf, Track>,
    names: HashMap<String, Vec<PathBuf>>,
}
impl Known {
    fn new(tracks: HashMap<PathBuf, Track>) -> Self {
        let mut names: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for (path, t) in tracks.iter().filter(|(_, t)| t.bpm.is_some()) {
            names.entry(file_name(&t.file)).or_default().push(path.clone());
        }
        Self { tracks, names }
    }
    pub(super) fn at(&self, path: &Path) -> Option<&Track> {
        self.tracks.get(path)
    }
    /// A file moved to another folder, still known at the old place: the same name and length
    pub(super) fn elsewhere(&self, file: &Track) -> Option<&Track> {
        let same = self.names.get(&file_name(&file.file))?.iter().filter_map(|p| self.tracks.get(p));
        same.filter(|k| (k.len - file.len).abs() < 1.5).max_by_key(|k| (k.plays, k.stars, k.added))
    }
}
/// The same name however its accents and capitals are written
fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).nfc().collect::<String>().to_lowercase()
}

/// Traktor's newest collection under ~/Documents/Native Instruments
pub fn find(home: &Path) -> Option<PathBuf> {
    std::fs::read_dir(home.join("Documents/Native Instruments"))
        .ok()?
        .flatten()
        .map(|d| d.path().join("collection.nml"))
        .filter_map(|p| Some((p.metadata().ok()?.modified().ok()?, p)))
        .max()
        .map(|(_, p)| p)
}

/// Reads a collection
pub fn read(collection: &Path) -> Result<Known, String> {
    let xml = std::fs::read_to_string(collection).map_err(|e| format!("Cannot read Traktor's collection: {e}"))?;
    parse(&xml).map(Known::new).map_err(|e| format!("Traktor's collection is damaged: {e}"))
}

/// Days since 1970 of a civil date
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let yoe = y.rem_euclid(400);
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

/// Its tracks, by path
fn parse(xml: &str) -> Result<HashMap<PathBuf, Track>, String> {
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
                stars: (info("RANKING").parse::<f64>().unwrap_or(0.0) / 51.0).round().min(5.0) as u8,
                plays: info("PLAYCOUNT").parse().unwrap_or(0),
                grid: grid.map(|g| g / 1000.0),
                ..Track::default()
            },
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let c = parse(x).unwrap();
        let t = &c[Path::new("/Users/me/Music/a.flac")];
        assert_eq!((t.title.as_str(), t.stars, t.plays, t.year, t.key.as_str()), ("A & B", 4, 7, Some(2025), "8m"));
        assert_eq!(t.added, days(2026, 5, 10) * 86400);
        assert!((t.grid.unwrap() - 0.7996).abs() < 1e-9);
    }
}
