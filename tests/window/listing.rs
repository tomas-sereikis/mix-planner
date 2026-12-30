use crate::desk::Desk;
use mix_planner::planner::{OfferAfter, Sound};
use std::collections::HashSet;

pub const ALL: &[(&str, fn())] = &[
    ("search", search),
    ("maybe", maybe),
    ("stars", stars),
    ("menu", menu),
    ("alike", alike),
    ("narrowed", narrowed),
    ("filters-stay", filters_stay),
    ("keys", keys),
    ("offers", offers),
    ("carrying", carrying),
    ("in-mix", in_mix),
    ("left-out", left_out),
    ("key-menu", key_menu),
];

fn key(desk: &mut Desk) -> String {
    desk.with(|p, _| p.list.filters.key.clone())
}
fn found_keys(desk: &mut Desk) -> HashSet<String> {
    desk.rows(|t| t.key.clone()).into_iter().collect()
}
fn set<const N: usize>(keys: [&str; N]) -> HashSet<String> {
    keys.map(String::from).into()
}
fn listened(desk: &mut Desk) -> f64 {
    desk.with(|p, _| p.sound.listened_share()).expect("nothing is listened to")
}

fn search() {
    let mut desk = Desk::new("search");
    assert!(desk.with(|p, _| p.tracks.len()) > 1000);
    desk.shot("empty");
    desk.search("rave angel");
    assert!(desk.rows(|t| t.title.clone())[0].contains("Rave Angel"));
    desk.click("cover 0");
    let from = listened(&mut desk);
    assert!((0.32..0.36).contains(&from), "from {from}");
    assert!(desk.mix().clips.is_empty());
    let wave = desk.find("wave 0").unwrap();
    assert!(f64::from(wave.size.height) > 40.0 && f64::from(wave.size.width) > 200.0, "easy to hit: {:?}", wave.size);
    desk.shot("listening");
    desk.click_at((f64::from(wave.left() + wave.size.width * 0.7), f64::from(wave.top()) + 5.0));
    let from = listened(&mut desk);
    assert!((0.69..0.73).contains(&from), "from {from}");
    // The keys belong to the search box while it is typed in
    desk.key("escape");
    desk.search("rave angel");
    desk.click("key 12m");
    desk.search("rave angel");
    desk.key("enter");
    assert_eq!(desk.mix().clips.len(), 1);
    assert!(desk.with(|p, _| p.sound.listened().is_none()), "adding ends the listening");
}

fn maybe() {
    let mut desk = Desk::with_set("maybe", 1);
    desk.search("insomnia (daxson");
    desk.click("fit");
    desk.key("n");
    desk.search("obey the code");
    desk.click("maybe 0");
    desk.search("");
    desk.key("escape");
    assert_eq!(desk.with(|p, _| p.list.maybe), 2);
    desk.click("maybe");
    assert_eq!(desk.with(|p, _| p.list.found.len()), 2);
    desk.shot("maybe");
    let mut desk = desk.reopen();
    assert_eq!(desk.with(|p, _| (p.list.maybe, p.list.found.len())), (2, 2), "found the way it was left");
    desk.with(|p, cx| p.new_mix(cx));
    assert_eq!(desk.with(|p, _| p.list.maybe), 0, "each mix has its own");
    assert_eq!(desk.files("mixes"), 1);
}

fn stars() {
    let mut desk = Desk::new("stars");
    desk.search("underworld");
    let (count, title) = (desk.rows(|_| ()).len(), desk.rows(|t| t.title.clone())[0].clone());
    let stars = |desk: &mut Desk| desk.rows(|t| t.stars)[0];
    if stars(&mut desk) == 4 {
        desk.click("star 4 of 0");
    }
    desk.click("star 4 of 0");
    assert_eq!(stars(&mut desk), 4);
    desk.shot("stars");
    desk.click("hide 0");
    assert_eq!(desk.rows(|_| ()).len(), count - 1);
    let mut desk = desk.reopen();
    desk.click("hidden");
    assert_eq!((desk.rows(|t| t.title.clone())[0].as_str(), stars(&mut desk)), (title.as_str(), 4));
    desk.click("star 4 of 0");
    assert_eq!(stars(&mut desk), 0);
    desk.click("hide 0");
    assert!(desk.find("hidden").is_none());
    desk.search("underworld");
    assert_eq!(desk.rows(|_| ()).len(), count);
}

fn menu() {
    let mut desk = Desk::new("menu");
    let open = |desk: &mut Desk| {
        let (x, y) = desk.place("row 0");
        desk.right_click_at((x - 300.0, y));
    };
    desk.search("insomnia");
    let before = desk.rows(|t| t.title.clone());
    open(&mut desk);
    desk.shot("menu");
    desk.choose("Maybe for this mix");
    assert_eq!(desk.with(|p, _| (p.list.maybe, p.menu.clone())), (1, None));
    open(&mut desk);
    desk.key("escape");
    assert!(desk.with(|p, _| p.menu.is_none()));
    open(&mut desk);
    // A press elsewhere only closes it
    desk.click("play");
    assert!(desk.with(|p, _| p.menu.is_none() && !p.sound.is_active()));
    desk.search("insomnia");
    open(&mut desk);
    desk.choose("Never show again");
    assert_eq!(desk.rows(|t| t.title.clone()), before[1..]);
    open(&mut desk);
    desk.choose("Add to the mix");
    assert_eq!(desk.mix().clips.len(), 1);
    desk.click("hidden");
    open(&mut desk);
    desk.choose("Show in the lists again");
    assert!(desk.find("hidden").is_none());
}

fn alike() {
    let mut desk = Desk::with_set("alike", 1);
    let place = desk.clip_button(0, 1);
    desk.click_at(place);
    assert!(desk.find("alike").is_some());
    desk.until("measuring", |p| p.list.alike.as_ref().is_some_and(|a| a.known.len() > 25));
    // Every key is offered, until one is chosen; which tracks are measured first depends on the machine
    desk.until("many keys", |p| p.list.found.iter().map(|m| &p.tracks[m.index].key).collect::<HashSet<_>>().len() > 6);
    desk.shot("alike");
    desk.key("m");
    assert!(found_keys(&mut desk).len() < 6);
    desk.click("alike");
    assert!(desk.find("alike").is_none());
}

fn narrowed() {
    let mut desk = Desk::new("narrowed");
    desk.click("year");
    desk.choose("Classics, up to 2010");
    assert!(desk.with(|p, _| p.menu.is_none()));
    assert!(desk.rows(|t| t.year).into_iter().all(|y| y.is_some_and(|y| y <= 2010)));
    desk.click("sort TITLE");
    let titles = desk.rows(|t| t.title.to_lowercase());
    assert!(titles[0] <= titles[1] && titles.len() > 10);
}

/// Adding a track keeps the filters that were chosen
fn filters_stay() {
    let mut desk = Desk::with_set("filters-stay", 1);
    desk.with(|p, cx| p.set_offer_after(OfferAfter::Playhead, cx));
    desk.click("key 4m");
    desk.click("ANY");
    desk.click("folder Techno_Peak");
    desk.keys("down", 5);
    // The new track starts in view, however long the first one is
    desk.zoom_to(2.0, 0.0);
    let look = |desk: &mut Desk| desk.with(|p, _| (p.list.filters.clone(), p.list.current, p.head, p.view.scroll));
    let before = look(&mut desk);
    desk.key("enter");
    assert_eq!(desk.mix().clips.len(), 2);
    assert_eq!(look(&mut desk), before);
    desk.click("after");
    desk.choose("Track at the playhead");
    assert_eq!(key(&mut desk), "12m");
}

fn keys() {
    let mut desk = Desk::with_set("keys", 1);
    desk.click("key 8m");
    assert!(found_keys(&mut desk).len() > 1);
    desk.click("EXACT");
    assert_eq!(found_keys(&mut desk), set(["8m"]));
    desk.key("right");
    assert_eq!(found_keys(&mut desk), set(["9m"]));
    let spread = |desk: &mut Desk| {
        let mut all: Vec<f64> = desk.rows(|t| t.bpm).into_iter().flatten().collect();
        all.sort_by(f64::total_cmp);
        all[all.len() - 1] - all[0]
    };
    assert!(spread(&mut desk) < 19.0);
    desk.click("ANY");
    assert!(spread(&mut desk) > 30.0 && found_keys(&mut desk) == set(["9m"]), "the key stays");
    desk.click("±6%");
    desk.click("key 8m");
    desk.click("ENERGY ↑");
    assert_eq!(found_keys(&mut desk), set(["10m", "3m"]));
    desk.click("MATCHING");
    // The key beside the title on the timeline
    let head = desk.with(|p, _| p.head);
    let place = desk.with(|p, _| {
        (
            f64::from(p.view.origin.x) + p.key_places.iter().find(|k| matches!(k.0, mix_planner::planner::Hit::Button(..))).map(|k| (k.1 + k.2) / 2.0).unwrap(),
            f64::from(p.view.origin.y) + 34.0,
        )
    });
    desk.click_at(place);
    desk.choose("Find what goes with this key");
    assert_eq!((key(&mut desk).as_str(), desk.with(|p, _| p.head)), ("12m", head), "the playhead stays");
    // And the one of a track in the list
    desk.search("insomnia (daxson");
    desk.click("track key 0");
    desk.choose("Find what goes with this key");
    assert_eq!((key(&mut desk).as_str(), desk.with(|p, _| p.list.filters.text.clone())), ("3m", String::new()));
    assert_eq!(desk.mix().clips.len(), 1, "nothing is added");
    // Tempos are offered around the master
    desk.with(|p, cx| p.set_tempo(130.0, cx));
    let tempos: Vec<f64> = desk.rows(|t| t.bpm).into_iter().flatten().collect();
    assert!(!tempos.is_empty() && tempos.iter().all(|b| (122.0..=138.0).contains(b)));
}

/// The list looks at the track under the playhead, and adds after it
fn offers() {
    let mut desk = Desk::with_set("offers", 3);
    let (titles, mix) = (desk.titles(), desk.mix());
    desk.with(|p, cx| p.set_offer_after(OfferAfter::Playhead, cx));
    let last = mix.clips[2].track.key.clone();
    desk.with(|p, cx| p.seek(p.mix.total(), false, cx));
    assert_eq!(key(&mut desk), last);
    desk.with(|p, cx| p.seek(20.0, false, cx));
    assert_eq!(key(&mut desk), mix.clips[0].track.key);
    desk.key("enter");
    let now = desk.titles();
    assert_eq!((now.len(), &now[0], &now[2], &now[3]), (4, &titles[0], &titles[1], &titles[2]));
    let start = desk.mix().clips[1].start;
    assert!((desk.with(|p, _| p.head) - start).abs() < 1e-6, "moved on to the new track");
    desk.click("after");
    desk.choose("Last track of the mix");
    desk.with(|p, cx| p.seek(20.0, false, cx));
    assert_eq!(key(&mut desk), last);
}

fn carrying() {
    let mut desk = Desk::with_set("carrying", 1);
    let carry = |desk: &mut Desk, words: &str, to: (f64, f64)| {
        desk.search(words);
        let (x, y) = desk.place("row 0");
        let from = (x - 400.0, y);
        desk.hold(from, (to.0 - from.0, to.1 - from.1), gpui::Modifiers::default());
        desk.shot("carrying");
        desk.up(to, gpui::MouseButton::Left, 1);
    };
    carry(&mut desk, "nifra - madness", (1400.0, 150.0));
    desk.click("fit");
    carry(&mut desk, "rave till my grave", (1400.0, 150.0));
    desk.click("fit");
    assert!(desk.titles()[2].contains("Grave"));
    let place = desk.in_clip(1, 0.1, 60.0);
    carry(&mut desk, "i feel u feel", place);
    let titles = desk.titles();
    assert!(titles.len() == 4 && titles[1].contains("Feel"), "{titles:?}");
    let mix = desk.mix();
    assert!((1..4).all(|j| mix.off_by(j) == 0));
    carry(&mut desk, "obey the code", (700.0, 700.0));
    assert_eq!(desk.titles(), titles, "let go over the list: nothing");
    desk.key("cmd-z");
    assert_eq!(desk.mix().clips.len(), 3);
    desk.key("cmd-shift-z");
    assert_eq!(desk.titles(), titles);
    // A press without moving listens by the cover, and adds with two clicks on the row
    assert!(desk.with(|p, _| matches!(p.sound.state, Sound::Silent)));
    desk.search("obey the code");
    let (x, y) = desk.place("row 0");
    desk.double_click_at((x - 400.0, y));
    assert_eq!(desk.mix().clips.len(), 5);
}

/// Tracks of the mix are in the list too, and are found from the timeline
fn in_mix() {
    let mut desk = Desk::with_set("in-mix", 3);
    let track = desk.mix().clips[1].track.clone();
    let current = |desk: &mut Desk| desk.with(|p, _| p.current_file());
    desk.search("nifra - madness");
    assert!(desk.rows(|t| t.file.clone()).contains(&track.file), "found by its name");
    desk.key("escape");
    // The filters leave it out: its folder is shown
    desk.with(|p, cx| p.choose_key("5d", cx));
    assert!(!desk.rows(|t| t.file.clone()).contains(&track.file));
    let place = desk.clip_button(1, 2);
    desk.click_at(place);
    assert_eq!(current(&mut desk), Some(track.file.clone()));
    desk.shot("in-mix");
    let row = desk.with(|p, _| p.list.current);
    assert!(desk.find(&format!("row {row}")).is_some(), "scrolled to");
    // It stays when the playhead goes to another track
    desk.with(|p, cx| p.seek(1.0, false, cx));
    assert_eq!(current(&mut desk), Some(track.file));
    // The same and the rest in words, on the right button
    let place = desk.in_clip(2, 0.5, 60.0);
    desk.right_click_at(place);
    desk.shot("clip-menu");
    desk.choose("Show in the list");
    assert_eq!(current(&mut desk), Some(desk.mix().clips[2].track.file.clone()));
    let place = desk.in_clip(2, 0.5, 60.0);
    desk.right_click_at(place);
    desk.choose("Remove from the mix");
    assert_eq!(desk.mix().clips.len(), 2);
}

/// Whatever leaves tracks out is told above the list, and goes with one press
fn left_out() {
    let mut desk = Desk::with_set("left-out", 2);
    let all = desk.with(|p, _| p.tracks.iter().filter(|t| !t.hidden).count());
    desk.with(|p, cx| {
        p.choose_key("5d", cx);
        p.set_key_choice(mix_planner::model::search::KeyChoice::Exact, cx);
        p.set_tolerance(Some(3.0), cx);
        p.set_added(30, cx);
    });
    desk.settle();
    assert_eq!(desk.with(|p, _| p.narrowed_by()), ["5d exact", "BPM ±3%", "last 30 days"]);
    assert!(desk.rows(|_| ()).len() < all);
    desk.shot("left-out");
    desk.click("narrowed");
    assert_eq!(desk.rows(|_| ()).len(), all);
    assert!(desk.find("narrowed").is_none() && desk.with(|p, _| p.narrowed_by().is_empty()));
    // It stays so while the playhead goes to another track
    desk.with(|p, cx| p.seek(p.mix.clips[1].end - 5.0, false, cx));
    assert_eq!(desk.rows(|_| ()).len(), all);
}

/// A key that is pressed: the track is tried in another one, by ear, and comes into the mix so
fn key_menu() {
    use mix_planner::model::transposed;
    let mut desk = Desk::with_set("key-menu", 1);
    desk.search("nifra - madness");
    let (file, own) = desk.rows(|t| (t.file.clone(), t.key.clone()))[0].clone();
    desk.click("track key 0");
    desk.settle();
    desk.shot("key-menu");
    let listened = |desk: &mut Desk| desk.with(|p, _| p.sound.listened().cloned());
    assert_eq!(listened(&mut desk), None, "nothing is heard yet");
    desk.choose(&format!("Play in {}", transposed(&own, -1)));
    assert_eq!((listened(&mut desk), desk.with(|p, _| p.tuned(&file))), (Some(file.clone()), -1));
    desk.until("it is heard", |p| p.sound.listened_share().is_some());
    desk.wait(1.0);
    // Another one goes on from the same place, and the menu stays for the next
    let was = desk.with(|p, _| p.sound.listened_share()).unwrap();
    desk.choose(&format!("Play in {}", transposed(&own, 2)));
    desk.until("it is heard again", |p| p.sound.listened_share().is_some());
    let now = desk.with(|p, _| p.sound.listened_share()).unwrap();
    assert!((now - was).abs() < 0.02, "{was} {now}");
    desk.shot("key-tried");
    desk.key("escape");
    desk.key("enter");
    let mix = desk.mix();
    assert_eq!((mix.clips[1].semitones, mix.clips[1].last_key()), (2, transposed(&own, 2)));
    // The same menu on the timeline; what the line does further on goes along
    desk.with(|p, cx| {
        let i = p.mix.add_turn(1, p.mix.clips[1].start + 100.0).unwrap();
        p.mix.set_semitones(1, Some(i), 3);
        p.changed(cx);
    });
    desk.click("fit");
    let x = desk.with(|p, _| {
        let sign = p.key_places.iter().find(|k| k.0 == mix_planner::planner::Hit::Button(1, mix_planner::planner::Button::Key)).unwrap();
        f64::from(p.view.origin.x) + (sign.1 + sign.2) / 2.0
    });
    let (_, y) = desk.in_clip(1, 0.5, 10.0);
    desk.click_at((x, y));
    desk.shot("key-menu-clip");
    desk.choose(&format!("Play in {own}"));
    let clip = desk.mix().clips[1].clone();
    assert_eq!((clip.semitones, clip.turns[0].semitones), (0, 1));
}
