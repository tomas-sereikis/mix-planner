//! What a mix can be exported as, and playlists for DJ software. Each is a file of its own; no collection is touched.
use crate::model::Mix;
use crate::music::tempos::Change;
use serde::{Deserialize, Serialize};
use std::fmt::Write;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// The whole mix as it is heard. The others are playlists
    Mp3,
    /// rekordbox XML: the order, the beat grids, and cues where each track goes in, swaps and goes out
    Rekordbox,
    /// A crate: the order
    Serato,
    /// Read by Traktor and nearly everything else: the order
    Playlist,
}
impl Format {
    pub const ALL: [Self; 4] = [Self::Mp3, Self::Rekordbox, Self::Serato, Self::Playlist];
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp3 => "MP3 of the whole mix",
            Self::Rekordbox => "Playlist for rekordbox",
            Self::Serato => "Playlist for Serato",
            Self::Playlist => "Playlist for Traktor and others",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp3 => "mp3",
            Self::Rekordbox => "xml",
            Self::Serato => "crate",
            Self::Playlist => "m3u8",
        }
    }
    /// None: it is no playlist
    pub fn list(self, name: &str, mix: &Mix) -> Option<Vec<u8>> {
        match self {
            Self::Mp3 => None,
            Self::Rekordbox => Some(rekordbox(name, mix).into_bytes()),
            Self::Serato => Some(serato(mix)),
            Self::Playlist => Some(playlist(mix).into_bytes()),
        }
    }
}

fn playlist(mix: &Mix) -> String {
    let line = |c: &crate::model::Clip| {
        format!("#EXTINF:{},{} - {}\n{}\n", c.track.own(c.track.len).round(), one_line(&c.track.artist), one_line(&c.track.title), c.track.file)
    };
    format!("#EXTM3U\n{}", mix.clips.iter().map(line).collect::<String>())
}
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// For an attribute of XML
fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&apos;",
            // Not allowed in XML
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}
fn location(file: &str) -> String {
    let mut out = "file://localhost".to_string();
    for b in file.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b.into());
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}
/// "1m" → "Am": rekordbox tells keys that go together by their musical names
fn musical(open_key: &str) -> &'static str {
    const MINOR: [&str; 12] = ["Am", "Em", "Bm", "F#m", "Dbm", "Abm", "Ebm", "Bbm", "Fm", "Cm", "Gm", "Dm"];
    const MAJOR: [&str; 12] = ["C", "G", "D", "A", "E", "B", "F#", "Db", "Ab", "Eb", "Bb", "F"];
    let number = open_key.trim_end_matches(['m', 'd']).parse::<usize>().ok().filter(|n| (1..=12).contains(n));
    number.map_or("", |n| if open_key.ends_with('m') { MINOR[n - 1] } else { MAJOR[n - 1] })
}

/// By https://cdn.rekordbox.com/files/20200410160904/xml_format_list.pdf
fn rekordbox(name: &str, mix: &Mix) -> String {
    // A track that is in the mix twice is one track with the cues of both places
    let mut files: Vec<&str> = Vec::new();
    for clip in &mix.clips {
        if !files.contains(&clip.track.file.as_str()) {
            files.push(&clip.track.file);
        }
    }
    let mut tracks = String::new();
    for (id, file) in files.iter().enumerate() {
        let places = || mix.clips.iter().enumerate().filter(|(_, c)| c.track.file == **file);
        let Some((_, clip)) = places().next() else { continue };
        let t = &clip.track;
        let _ = writeln!(
            tracks,
            r#"    <TRACK TrackID="{}" Name="{}" Artist="{}" TotalTime="{}" AverageBpm="{:.2}" Tonality="{}" Location="{}">"#,
            id + 1,
            escaped(&t.title),
            escaped(&t.artist),
            t.own(t.len).round(),
            t.bpm,
            musical(&t.key),
            escaped(&location(file))
        );
        if let Some(grid) = t.grid {
            // Between two tempos an even one, by which the beats come out
            let between = |c: &Change| [(c.from, c.beats * 60.0 / (c.to - c.from)), (c.to, c.after)];
            for (from, bpm) in [(t.own(grid), t.bpm)].into_iter().chain(t.tempos.0.iter().flat_map(between)) {
                let _ = writeln!(tracks, r#"      <TEMPO Inizio="{from:.3}" Bpm="{bpm:.2}" Metro="4/4" Battito="1"/>"#);
            }
        }
        for (label, second) in places().flat_map(|(j, _)| cues(mix, j)) {
            let _ = writeln!(tracks, r#"      <POSITION_MARK Name="{label}" Type="0" Start="{second:.3}" Num="-1"/>"#);
        }
        tracks += "    </TRACK>\n";
    }
    let id = |file: &str| files.iter().position(|f| *f == file).map_or(0, |i| i + 1);
    let list: String = mix.clips.iter().map(|c| format!("        <TRACK Key=\"{}\"/>\n", id(&c.track.file))).collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<DJ_PLAYLISTS Version="1.0.0">
  <PRODUCT Name="Mix Planner" Version="{}" Company=""/>
  <COLLECTION Entries="{}">
{tracks}  </COLLECTION>
  <PLAYLISTS>
    <NODE Type="0" Name="ROOT" Count="1">
      <NODE Name="{}" Type="1" KeyType="0" Entries="{}">
{list}      </NODE>
    </NODE>
  </PLAYLISTS>
</DJ_PLAYLISTS>
"#,
        env!("CARGO_PKG_VERSION"),
        files.len(),
        escaped(name),
        mix.clips.len()
    )
}
/// Where clip j starts, takes the bass over, gives way to the next one and is gone, in seconds of its track
fn cues(mix: &Mix, j: usize) -> Vec<(&'static str, f64)> {
    let clip = &mix.clips[j];
    let place = |second: f64| clip.track.own(mix.to_track(clip, second).clamp(0.0, clip.track.len));
    let mut cues = vec![("In", clip.track.own(clip.from))];
    if j > 0 && clip.overlap > 0.0 {
        cues.push(("Swap in", place(mix.swap_second(j))));
    }
    if let Some(next) = mix.clips.get(j + 1).filter(|n| n.overlap > 0.0) {
        cues.push(("Next in", place(next.start)));
        cues.push(("Swap out", place(mix.swap_second(j + 1))));
    }
    cues.push(("Out", clip.track.own(clip.to)));
    cues
}

/// By https://github.com/mixxxdj/mixxx/wiki/Serato-Database-Format
fn serato(mix: &Mix) -> Vec<u8> {
    let text = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    let record = |tag: &str, data: &[u8]| [tag.as_bytes(), &(data.len() as u32).to_be_bytes(), data].concat();
    let track = |file: &str| record("otrk", &record("ptrk", &text(on_its_drive(file))));
    let head = record("vrsn", &text("1.0/Serato ScratchLive Crate"));
    [head].into_iter().chain(mix.clips.iter().map(|c| track(&c.track.file))).flatten().collect()
}
/// Without the drive: "/Volumes/USB/Gigs/a.mp3" → "Gigs/a.mp3"
fn on_its_drive(file: &str) -> &str {
    let inside = file.strip_prefix("/Volumes/").and_then(|rest| rest.split_once('/')).map(|(_, path)| path);
    inside.unwrap_or_else(|| file.trim_start_matches('/'))
}

/// A name that can be given to a file
pub fn file_name(name: &str, format: Format) -> String {
    let name: String = name.chars().map(|c| if matches!(c, '/' | ':' | '\\') || c.is_control() { '-' } else { c }).collect();
    format!("{}.{}", name.trim().trim_start_matches('.'), format.extension())
}
/// Where the software looks for it, if it is on this computer
pub fn folder(home: &Path, format: Format) -> std::path::PathBuf {
    let music = home.join("Music");
    let crates = music.join("_Serato_/Subcrates");
    if format == Format::Serato && crates.is_dir() {
        crates
    } else {
        music
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Track;

    fn mix() -> Mix {
        let mut mix = Mix::default();
        for (file, key) in [("/Users/me/Müsic/A & B #1.flac", "8m"), ("/Volumes/USB/Gigs/two.mp3", "1d"), ("/Users/me/Müsic/A & B #1.flac", "8m")] {
            let title = format!("<{}>", file.rsplit('/').next().unwrap());
            let track = Track {
                file: file.into(),
                title,
                artist: "Me".into(),
                bpm: 128.0,
                key: key.into(),
                len: 300.0,
                grid: Some(0.5),
                phrases: vec![],
                confidence: None,
                corrected: false,
                loudness: None,
                tempos: Default::default(),
                gone: false,
                guessed: false,
            };
            mix.add(track, mix.clips.len());
        }
        mix
    }

    #[test]
    fn rekordbox_gets_the_order_the_grids_and_the_cues() {
        let mix = mix();
        let xml = String::from_utf8(Format::Rekordbox.list("Q&A \"1\"", &mix).unwrap()).unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let all = |name: &str| doc.descendants().filter(|n| n.has_tag_name(name)).collect::<Vec<_>>();
        let tracks: Vec<_> = all("TRACK").into_iter().filter(|t| t.has_attribute("TrackID")).collect();
        assert_eq!(tracks.len(), 2, "one that comes twice is there once");
        assert_eq!(tracks[0].attribute("Location"), Some("file://localhost/Users/me/M%C3%BCsic/A%20%26%20B%20%231.flac"));
        assert_eq!(
            (tracks[0].attribute("Name"), tracks[0].attribute("Tonality"), tracks[1].attribute("Tonality")),
            (Some("<A & B #1.flac>"), Some("Bbm"), Some("C"))
        );
        assert_eq!(all("TEMPO")[0].attribute("Inizio"), Some("0.500"));
        let order: Vec<_> = all("TRACK").into_iter().filter_map(|t| t.attribute("Key")).collect();
        assert_eq!(order, ["1", "2", "1"]);
        let list = doc.descendants().find(|n| n.attribute("Type") == Some("1") && n.has_tag_name("NODE")).unwrap();
        assert_eq!((list.attribute("Name"), list.attribute("Entries")), (Some("Q&A \"1\""), Some("3")));
        let marks: Vec<_> = tracks[1].children().filter(|n| n.has_tag_name("POSITION_MARK")).collect();
        let names: Vec<_> = marks.iter().filter_map(|m| m.attribute("Name")).collect();
        assert_eq!(names, ["In", "Swap in", "Next in", "Swap out", "Out"]);
        let seconds: Vec<f64> = marks.iter().map(|m| m.attribute("Start").unwrap().parse().unwrap()).collect();
        assert!(seconds.windows(2).all(|w| w[0] <= w[1]) && seconds[0] >= 0.0 && seconds[4] <= 300.0, "{seconds:?}");
    }
    #[test]
    fn serato_gets_paths_on_their_drives() {
        let bytes = Format::Serato.list("x", &mix()).unwrap();
        let (mut at, mut found) = (0, Vec::new());
        while at < bytes.len() {
            let long = u32::from_be_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
            let nested = &bytes[at..at + 4] == b"otrk";
            let data = &bytes[at + if nested { 16 } else { 8 }..at + 8 + long];
            found.push(String::from_utf16(&data.chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()).unwrap());
            at += 8 + long;
        }
        assert_eq!(found, ["1.0/Serato ScratchLive Crate", "Users/me/Müsic/A & B #1.flac", "Gigs/two.mp3", "Users/me/Müsic/A & B #1.flac"]);
    }
    #[test]
    fn a_playlist_is_plain_and_file_names_are_safe() {
        let text = String::from_utf8(Format::Playlist.list("x", &mix()).unwrap()).unwrap();
        assert!(text.starts_with("#EXTM3U\n#EXTINF:300,Me - <A & B #1.flac>\n/Users/me/Müsic/A & B #1.flac\n"));
        assert_eq!(file_name("Q1 / Energy: 1", Format::Rekordbox), "Q1 - Energy- 1.xml");
    }
    #[test]
    fn keys_have_the_same_names_as_when_they_are_read() {
        for n in 1..=12 {
            for mode in ['m', 'd'] {
                let key = format!("{n}{mode}");
                assert_eq!(crate::music::library::open_key(musical(&key)), key);
            }
        }
        assert_eq!(musical(""), "");
    }
}
