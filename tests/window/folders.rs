//! The folder tree, on the user's own library and on small made-up ones.
use crate::desk::Desk;
use gpui::{ExternalPaths, FileDropEvent};
use mix_planner::backend::Collection;
use mix_planner::music::audio::Pcm;
use std::collections::HashSet;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub const ALL: &[(&str, fn())] = &[
    ("tree", tree),
    ("tree-tags", tags),
    ("first-run", first_run),
    ("disk", disk),
    ("closed", closed),
    ("same-names", same_names),
    ("moved", moved),
    ("gone", gone),
];

/// The folders under the library that the rows are from
fn styles(desk: &mut Desk) -> HashSet<String> {
    desk.rows(|t| t.file.split("/MusicLibrary/").nth(1).unwrap().split('/').next().unwrap().to_string()).into_iter().collect()
}
fn set<const N: usize>(names: [&str; N]) -> HashSet<String> {
    names.map(String::from).into()
}
/// Clicks so many seconds long at 140 BPM
fn write_track(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data = (0..44_100 * 25).flat_map(|i| [if i % 18_900 < 2000 { ((i % 18_900) as f32 * 0.01).sin() * 0.8 } else { 0.0 }; 2]).collect();
    std::fs::write(path, Pcm { rate: 44_100, data }.wav()).unwrap();
}
fn made_up(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mix-planner-music-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
fn titles(desk: &mut Desk) -> Vec<String> {
    let mut all = desk.rows(|t| t.title.clone());
    all.sort();
    all
}

fn tree() {
    let mut desk = Desk::new("tree");
    let all = desk.rows(|_| ()).len();
    desk.click("folder Techno_Peak");
    assert_eq!(styles(&mut desk), set(["Techno_Peak"]));
    let shown = desk.with(|p, _| p.list.tree.folders.iter().find(|f| f.name == "Techno_Peak").map(|f| (f.fits, f.path.clone())).unwrap());
    assert_eq!(desk.rows(|_| ()).len(), shown.0);
    desk.with(|p, cx| {
        let house = p.list.tree.folders.iter().find(|f| f.name == "House").unwrap().path.clone();
        p.choose_folder(&house, true, cx);
    });
    assert_eq!(styles(&mut desk), set(["Techno_Peak", "House"]));
    desk.click("folder House");
    assert_eq!(styles(&mut desk), set(["House"]));
    desk.click("folder House");
    assert_eq!(desk.rows(|_| ()).len(), all, "once more on the only one: all of them");
    // Deeper, together with the other filters
    assert!(desk.find("folder 2026-Q4").is_none());
    desk.click("turn Trance_138");
    desk.click("folder 2026-Q4");
    desk.click("key 4m");
    assert!(desk.rows(|t| t.file.contains("/Trance_138/2026-Q4/")).into_iter().all(|x| x) && !desk.rows(|_| ()).is_empty());
    desk.shot("folders");
    let edge = desk.place("tree edge");
    desk.drag(edge, (60.0, 0.0));
    assert_eq!(desk.with(|p, _| p.tree_view().width), 330.0);
    let left = desk.with(|p, _| (p.tree_view().clone(), p.list.filters.clone()));
    desk.click("folder all");
    desk.add("rave angel");
    desk.with(|p, cx| p.choose_folder(&shown.1, false, cx));
    desk.click("fold tree");
    let mut desk = desk.reopen();
    assert!(desk.find("folder all").is_none(), "folded");
    desk.click("fold tree");
    assert_eq!(desk.with(|p, _| p.tree_view().clone()), left.0);
    assert_eq!(styles(&mut desk), set(["Techno_Peak"]), "the chosen folder is remembered with the mix");
    desk.click("folder all");
    desk.right_click("folder House");
    assert!(desk.find("item Remove from the app").is_none(), "only what was added can be taken out");
    desk.key("escape");
    desk.click("traktor");
    desk.choose("Do without Traktor");
    desk.until("reading without Traktor", |p| p.list.traktor == Collection::Off);
    assert!(desk.rows(|t| t.plays).into_iter().all(|n| n == 0));
}

fn tags() {
    let mut desk = Desk::new("tree-tags");
    let tag = |desk: &mut Desk, folder: &str, word: &str| {
        desk.right_click(&format!("folder {folder}"));
        desk.choose("Tag…");
        desk.type_text(word);
        desk.key("enter");
        let word = word.to_lowercase();
        desk.until("tagging", |p| p.list.tree.folders.iter().any(|f| f.name == folder && f.tags.iter().any(|t| t.to_lowercase() == word)));
        desk.settle();
    };
    assert!(desk.find("tag Energy").is_none());
    tag(&mut desk, "EDM_Energy1", "Energy");
    desk.key("escape");
    tag(&mut desk, "Techno_Peak", "energy");
    desk.key("escape");
    tag(&mut desk, "Progressive", "Mixing");
    desk.shot("tag-panel");
    desk.key("escape");
    assert_eq!(desk.with(|p, _| p.list.tree.tags()), ["Energy", "Mixing"], "the same word is one tag");
    desk.click("tag Energy");
    assert_eq!(styles(&mut desk), set(["EDM_Energy1", "Techno_Peak"]));
    desk.click("tag Mixing");
    assert_eq!(styles(&mut desk), set(["EDM_Energy1", "Techno_Peak", "Progressive"]));
    desk.shot("tags");
    desk.click("tag Energy");
    desk.click("folder Techno_Peak");
    assert!(desk.rows(|_| ()).is_empty(), "a folder and a tag have to fit both");
    desk.shot("nothing-fits");
    desk.click("show all here");
    let all = desk.with(|p, _| p.count_here());
    assert!(all > 100 && desk.rows(|_| ()).len() == all && styles(&mut desk) == set(["Techno_Peak"]));
    desk.click("tag Mixing");
    // Taken off: the filter goes with the tag
    desk.right_click("folder Progressive");
    desk.choose("Tag…");
    desk.with(|p, cx| {
        let path = p.list.tree.folders.iter().find(|f| f.name == "Progressive").unwrap().path.clone();
        p.tag_folder(&path, "Mixing", false, cx);
    });
    desk.until("taking a tag off", |p| p.list.tree.tags().len() == 1);
    assert_eq!(styles(&mut desk), set(["Techno_Peak"]));
    let mut desk = desk.reopen();
    assert_eq!(desk.with(|p, _| p.list.tree.tags()), ["Energy"]);
}

fn first_run() {
    let music = made_up("first");
    write_track(&music.join("Gigs/Artist - One.wav"));
    let mut desk = Desk::with_folders(made_up("first-data"), &[]);
    assert!(desk.find("first folder").is_some());
    desk.shot("first-run");
    let position = gpui::point(gpui::px(900.0), gpui::px(700.0));
    desk.send(FileDropEvent::Entered { position, paths: ExternalPaths([music.clone()].into_iter().collect()) });
    desk.send(FileDropEvent::Submit { position });
    desk.until("reading the folder", |p| !p.tracks.is_empty());
    desk.settle();
    assert_eq!(titles(&mut desk), ["One"]);
    assert!(desk.find("first folder").is_none() && desk.find("folder Gigs").is_some());
    // The same again, one inside it, and something that is no folder
    for (path, why) in [(music.clone(), "already here"), (music.join("Gigs"), "inside a folder"), (music.join("Gigs/Artist - One.wav"), "not a folder")] {
        desk.with(|p, cx| p.add_folders(vec![path], cx));
        desk.until(why, |p| p.message.contains(why));
    }
    let root = music.file_name().unwrap().to_string_lossy().to_string();
    desk.right_click(&format!("folder {root}"));
    desk.choose("Remove from the app");
    desk.until("removing", |p| p.tracks.is_empty());
    assert!(music.join("Gigs/Artist - One.wav").exists());
    let _ = std::fs::remove_dir_all(music);
}

/// Files that come and go, and a disk that is taken out
fn disk() {
    let (music, usb) = (made_up("disk"), made_up("usb"));
    write_track(&music.join("A - One.wav"));
    write_track(&usb.join("B - Two.wav"));
    let mut desk = Desk::with_folders(made_up("disk-data"), &[&music.to_string_lossy(), &usb.to_string_lossy()]);
    assert_eq!(titles(&mut desk), ["One", "Two"]);
    // The samples of a project are left out, a track beside them is not
    std::fs::create_dir_all(music.join("New/Ableton Project Info")).unwrap();
    write_track(&music.join("New/Samples/Imported/kick.wav"));
    write_track(&music.join("New/C - Three.wav"));
    desk.until("a new file", |p| p.tracks.len() == 3);
    std::fs::remove_file(music.join("A - One.wav")).unwrap();
    desk.until("a deleted file", |p| p.tracks.len() == 2);
    let out = usb.with_extension("out");
    std::fs::rename(&usb, &out).unwrap();
    desk.until("the disk is out", |p| p.tracks.iter().any(|t| t.away));
    desk.settle();
    assert_eq!(titles(&mut desk), ["Three", "Two"]);
    let file = usb.join("B - Two.wav").to_string_lossy().to_string();
    desk.with(|p, cx| p.listen(&file, None, cx));
    assert!(desk.with(|p, _| p.sound.listened().is_none() && p.message.contains("not connected")));
    desk.shot("offline");
    std::fs::rename(&out, &usb).unwrap();
    desk.until("the disk is back", |p| p.tracks.iter().all(|t| !t.away));
    let _ = (std::fs::remove_dir_all(music), std::fs::remove_dir_all(usb));
}

/// A moved folder keeps its ratings, tags and mixes with their steps
/// Folders of the same name in two open folders are each chosen by a click of their own
fn same_names() {
    let music = made_up("names");
    for (style, title) in [("House", "One"), ("Techno", "Two")] {
        write_track(&music.join(format!("{style}/2024-Q4/A - {title}.wav")));
    }
    let mut desk = Desk::with_folders(made_up("names-data"), &[&music.to_string_lossy()]);
    desk.click("turn House");
    desk.click("turn Techno");
    for (style, title) in [("House", "One"), ("Techno", "Two"), ("House", "One")] {
        let above = desk.place(&format!("folder {style}"));
        desk.click_at((above.0, above.1 + 24.0));
        assert_eq!(titles(&mut desk), [title], "2024-Q4 of {style}");
    }
    let _ = std::fs::remove_dir_all(music);
}
/// macOS does not let the app read a folder until the user has pointed at it
fn closed() {
    let music = made_up("closed");
    write_track(&music.join("X/A - One.wav"));
    let mut desk = Desk::with_folders(made_up("closed-data"), &[&music.to_string_lossy()]);
    assert_eq!(titles(&mut desk), ["One"]);
    let may = |mode| std::fs::set_permissions(&music, std::fs::Permissions::from_mode(mode)).unwrap();
    may(0o000);
    desk.until("it is closed", |p| p.tracks.len() == 1 && p.tracks[0].away && p.list.tree.folders.iter().all(|f| f.closed));
    assert_eq!(desk.with(|p, _| p.list.tree.root(1).path.clone()), music.to_string_lossy());
    let file = music.join("X/A - One.wav").to_string_lossy().to_string();
    desk.with(|p, cx| p.listen(&file, None, cx));
    assert!(desk.with(|p, _| p.sound.listened().is_none() && p.message.contains("choose the folder")));
    desk.shot("closed");
    may(0o755);
    let same = music.to_string_lossy().to_string();
    desk.with(|p, cx| p.move_folder(&same, &music, cx));
    desk.until("it is open", |p| p.tracks.len() == 1 && !p.tracks[0].away && p.list.tree.folders.iter().all(|f| !f.closed));
    let _ = std::fs::remove_dir_all(music);
}
fn moved() {
    let (old, new) = (made_up("old"), made_up("new"));
    write_track(&old.join("X/A - One.wav"));
    write_track(&old.join("X/B - Two.wav"));
    let mut desk = Desk::with_folders(made_up("moved-data"), &[&old.to_string_lossy()]);
    desk.until("measuring", |p| p.tracks.iter().all(|t| t.bpm.is_some()));
    desk.add("one");
    desk.add("two");
    let (folder, file) = (old.join("X").to_string_lossy().to_string(), old.join("X/A - One.wav").to_string_lossy().to_string());
    desk.with(|p, cx| {
        p.rate(&file, 4, cx);
        p.tag_folder(&folder, "Energy", true, cx);
        p.choose_folder(&folder, false, cx);
    });
    desk.until("tagging", |p| !p.list.tree.tags().is_empty());
    desk.skip(1.5);
    std::fs::rename(&old, &new).unwrap();
    desk.until("the folder is gone", |p| p.tracks.iter().all(|t| t.away));
    let from = old.to_string_lossy().to_string();
    desk.with(|p, cx| p.move_folder(&from, &std::env::temp_dir().join("nowhere"), cx));
    assert!(desk.with(|p, _| p.message.contains("not a folder")));
    desk.with(|p, cx| p.move_folder(&from, &new, cx));
    desk.until("moved", |p| p.tracks.len() == 2 && p.tracks.iter().all(|t| !t.away) && p.mix.clips.len() == 2);
    let new_file = new.join("X/A - One.wav").to_string_lossy().to_string();
    let check = |desk: &mut Desk| {
        assert_eq!(
            desk.with(|p, _| (p.mix.clips[0].track.file.clone(), p.track(&new_file).unwrap().stars, p.list.tree.tags())),
            (new_file.clone(), 4, vec!["Energy".to_string()])
        );
    };
    check(&mut desk);
    assert_eq!(desk.with(|p, _| p.list.filters.folders.clone()), [new.join("X").to_string_lossy().to_string()]);
    desk.key("cmd-z");
    assert_eq!(desk.mix().clips.len(), 1);
    desk.key("cmd-shift-z");
    assert_eq!(desk.mix().clips.len(), 2);
    let mut desk = desk.reopen();
    check(&mut desk);
    let _ = std::fs::remove_dir_all(new);
}

/// A track that is not there, or that nobody knows any more, keeps its place in the mix
fn gone() {
    let music = made_up("gone");
    let file = |name: &str| music.join("X").join(name);
    for name in ["A - One.wav", "B - Two.wav", "C - Three.wav"] {
        write_track(&file(name));
    }
    let mut desk = Desk::with_folders(made_up("gone-data"), &[&music.to_string_lossy()]);
    desk.until("measuring", |p| p.tracks.len() == 3 && p.tracks.iter().all(|t| t.bpm.is_some()));
    ["one", "two", "three"].into_iter().for_each(|t| desk.add(t));
    desk.until("analysed", |p| p.mix.clips.iter().all(|c| p.waves.contains_key(&c.track.file)));
    desk.overlap(1, 4.0);
    desk.with(|p, cx| p.rename("Set", cx));
    let places = |desk: &mut Desk| desk.mix().clips.iter().map(|c| (c.track.title.clone(), (c.start * 1e3).round(), (c.end * 1e3).round())).collect::<Vec<_>>();
    let all = places(&mut desk);
    assert_eq!(all.len(), 3);

    // As if it was never measured: the mix knows the tempo itself
    let again = std::fs::File::options().write(true).open(file("B - Two.wav")).unwrap();
    again.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(4000)).unwrap();
    let mut desk = desk.reopen();
    assert_eq!(places(&mut desk), all);
    assert!(desk.mix().clips.iter().all(|c| !c.track.is_silent()) && desk.with(|p, _| p.message.is_empty()));

    // Deleted while the mix is open
    std::fs::remove_file(file("B - Two.wav")).unwrap();
    desk.until("it is gone", |p| p.mix.clips[1].track.gone);
    assert_eq!(places(&mut desk), all);
    assert!(desk.with(|p, _| p.message.contains("its place is kept: Two")));
    desk.click("fit");
    desk.shot("gone");
    // The rest plays, over the hole too, and an edit keeps it
    desk.with(|p, cx| p.seek(p.mix.clips[1].start - 2.0, true, cx));
    desk.wait(0.5);
    assert!(desk.with(|p, _| p.sound.is_playing()));
    desk.key("space");
    desk.with(|p, cx| {
        p.mix.clips[2].set_volume(-3.0);
        p.changed(cx);
        p.export_now(cx);
    });
    assert!(desk.with(|p, _| p.message.contains("would have a hole")));
    let mut desk = desk.reopen();
    assert_eq!((places(&mut desk), desk.mix().clips[1].track.gone, desk.mix().clips[2].volume), (all.clone(), true, -3.0));
    desk.key("cmd-z");
    assert_eq!((places(&mut desk), desk.mix().clips[2].volume), (all.clone(), 0.0));

    // It comes back in another folder
    write_track(&music.join("Y/B - Two.wav"));
    desk.until("it is found", |p| !p.mix.clips[1].track.gone);
    assert_eq!(places(&mut desk), all);
    assert!(desk.mix().clips[1].track.file.contains("/Y/"));
    let _ = std::fs::remove_dir_all(music);
}
