use mix_planner::model::search::{search, searchable, Criteria, KeyChoice, SortBy};
use mix_planner::music::library::Track;
use mix_planner::music::sounds::Alike;
use std::collections::{HashMap, HashSet};

fn track(title: &str, change: impl FnOnce(&mut Track)) -> Track {
    let mut t = Track {
        file: format!("/music/{title}.flac"),
        title: title.into(),
        artist: "Tiësto".into(),
        bpm: Some(150.0),
        key: "8m".into(),
        folder: "Trance".into(),
        added: 1000,
        year: Some(2024),
        ..Track::default()
    };
    change(&mut t);
    t
}
fn library() -> Vec<Track> {
    vec![
        track("Same", |t| t.stars = 2),
        track("Near tempo", |t| t.bpm = Some(148.0)),
        track("Neighbour", |t| (t.key, t.year, t.stars) = ("9m".into(), Some(2005), 5)),
        track("Other mode", |t| (t.bpm, t.key, t.folder) = (Some(151.0), "8d".into(), "House".into())),
        track("Boost", |t| (t.key, t.added) = ("10m".into(), 9000)),
        track("Clash", |t| t.key = "3m".into()),
        track("Too slow", |t| t.bpm = Some(128.0)),
        track("No tempo", |t| t.bpm = None),
        track("No key", |t| t.key = String::new()),
    ]
}
fn usual<'a>() -> Criteria<'a> {
    Criteria {
        key: Some("8m"),
        any_key: false,
        key_choice: KeyChoice::Matching,
        bpm: 150.0,
        tolerance: Some(6.0),
        text: "",
        year: 0,
        since: 0,
        folders: &[],
        only: None,
        alike: None,
        used: HashSet::new(),
        sort: SortBy::Match,
    }
}
fn among(tracks: &[Track], criteria: &Criteria) -> Vec<String> {
    let texts: Vec<String> = tracks.iter().map(searchable).collect();
    search(tracks, &texts, criteria).into_iter().map(|m| tracks[m.index].title.clone()).collect()
}
fn names(criteria: &Criteria) -> Vec<String> {
    among(&library(), criteria)
}

#[test]
fn offers_matching_keys_and_tempos_best_first() {
    assert_eq!(names(&usual()), ["Same", "Near tempo", "Neighbour", "Other mode", "Boost"]);
    assert_eq!(names(&Criteria { tolerance: Some(1.0), ..usual() }), ["Same", "Neighbour", "Other mode", "Boost"]);
    let any = names(&Criteria { tolerance: None, ..usual() });
    assert!(any.contains(&"Too slow".into()) && any.contains(&"No tempo".into()) && !any.contains(&"Clash".into()));
    let all: Vec<String> = library().into_iter().map(|t| t.title).collect();
    assert_eq!(names(&Criteria { key: None, tolerance: None, ..usual() }), all, "in the order of the library");
}
#[test]
fn every_key_choice_offers_its_own() {
    let wheel: Vec<Track> = ["m", "d"].iter().flat_map(|mode| (1..=12).map(move |i| track(&format!("{i}{mode}"), |t| t.key = format!("{i}{mode}")))).collect();
    for (key, key_choice, expected) in [
        ("8m", KeyChoice::Smooth, vec!["7m", "8d", "8m", "9m"]),
        ("8m", KeyChoice::Up, vec!["10m", "3m"]),
        ("8m", KeyChoice::Down, vec!["1m", "6m"]),
        ("8m", KeyChoice::Mood, vec!["11d", "7d", "9d"]),
        ("11d", KeyChoice::Mood, vec!["10m", "12m", "8m"]),
        ("8m", KeyChoice::Matching, vec!["10m", "7m", "8d", "8m", "9m"]),
        ("8m", KeyChoice::Exact, vec!["8m"]),
    ] {
        let mut found = among(&wheel, &Criteria { key: Some(key), key_choice, tolerance: None, ..usual() });
        found.sort();
        assert_eq!(found, expected, "{key} {key_choice:?}");
    }
}
#[test]
fn words_are_looked_for_everywhere() {
    assert_eq!(names(&Criteria { text: "clash TIESTO", ..usual() }), ["Clash"]);
    assert_eq!(names(&Criteria { text: "  slow  too ", ..usual() }), ["Too slow"]);
    assert!(names(&Criteria { text: "nothing here", ..usual() }).is_empty());
}
#[test]
fn year_date_folder_and_used_tracks() {
    assert_eq!(names(&Criteria { year: -2010, ..usual() }), ["Neighbour"]);
    assert!(!names(&Criteria { year: 2020, ..usual() }).contains(&"Neighbour".into()));
    assert_eq!(names(&Criteria { since: 5000, ..usual() }), ["Boost"]);
    assert_eq!(names(&Criteria { folders: &["House".into()], ..usual() }), ["Other mode"]);
    assert_eq!(names(&Criteria { folders: &["House".into(), "Trance".into()], ..usual() }).len(), 5);
    assert!(!names(&Criteria { used: HashSet::from(["/music/Same.flac"]), ..usual() }).contains(&"Same".into()));
}
#[test]
fn marked_tracks_show_whatever_the_filters() {
    let marked = |t: &Track| ["Clash", "Too slow", "Same"].contains(&t.title.as_str());
    let house = ["House".to_string()];
    assert_eq!(names(&Criteria { only: Some(&marked), folders: &house, ..usual() }), ["Same", "Too slow", "Clash"]);
    assert_eq!(names(&Criteria { only: Some(&marked), used: HashSet::from(["/music/Same.flac"]), ..usual() }), ["Too slow", "Clash"]);
    assert_eq!(names(&Criteria { only: Some(&marked), text: "slow", ..usual() }), ["Too slow"]);
}
#[test]
fn what_sounds_alike_comes_nearest_first_within_the_filters() {
    let known: HashMap<String, Alike> = [("Boost", 0.2), ("Same", 0.5), ("Clash", 0.1)]
        .into_iter()
        .map(|(title, distance)| (format!("/music/{title}.flac"), Alike { file: format!("/music/{title}.flac"), distance, close: [false; 4] }))
        .collect();
    let alike = Some(&known);
    assert_eq!(names(&Criteria { alike, ..usual() }), ["Boost", "Same"]);
    assert_eq!(names(&Criteria { alike, any_key: true, ..usual() }), ["Clash", "Boost", "Same"]);
}
#[test]
fn a_hidden_track_is_found_only_among_the_hidden() {
    let gone = [track("Gone", |t| t.hidden = true)];
    let any = || Criteria { key: None, tolerance: None, ..usual() };
    assert!(among(&gone, &any()).is_empty());
    assert!(among(&gone, &Criteria { text: "gone", ..any() }).is_empty());
    assert_eq!(among(&gone, &Criteria { only: Some(&|t| t.hidden), ..any() }), ["Gone"]);
}
#[test]
fn sorting_by_column() {
    let by = |sort| names(&Criteria { sort, ..usual() });
    assert_eq!(by(SortBy::Stars)[0], "Neighbour");
    assert_eq!(by(SortBy::Added)[0], "Boost");
    assert_eq!(by(SortBy::Title), ["Boost", "Near tempo", "Neighbour", "Other mode", "Same"]);
    assert_eq!(by(SortBy::Key)[..3], ["Same", "Near tempo", "Other mode"]);
    let all = names(&Criteria { key: None, tolerance: None, sort: SortBy::Key, ..usual() });
    assert_eq!(all.last().unwrap(), "No key");
}
