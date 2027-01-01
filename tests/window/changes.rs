//! A track that changes its tempo on the way.
use crate::desk::{Desk, Place};
use mix_planner::planner::Hit;

pub const ALL: &[(&str, fn())] = &[("changes", changes)];

fn sign(desk: &mut Desk, j: usize) -> Place {
    let of = |p: &mix_planner::planner::Planner| p.key_places.iter().find(|k| k.0 == Hit::Tempo(j)).map(|k| (k.1 + k.2) / 2.0);
    let x = desk.with(|p, _| of(p)).expect("the sign of a change");
    let y = desk.in_clip(j, 0.5, 10.0).1;
    (desk.with(|p, _| f64::from(p.view.origin.x)) + x, y)
}

fn changes() {
    let data = std::env::temp_dir().join(format!("mix-planner-window-changes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let music = data.join("music");
    std::fs::create_dir_all(&music).unwrap();
    std::fs::write(music.join("Somebody - Faster.wav"), crate::music::changing().wav()).unwrap();
    let mut desk = Desk::with_folders(data, &[music.to_str().unwrap()]);
    desk.until("its tempo is found", |p| p.tracks.iter().any(|t| t.bpm.is_some()));
    // The list tells it by itself
    for _ in 0..600 {
        desk.with(|p, cx| p.take_changes(cx));
        if desk.with(|p, _| p.tracks[0].tempos.is_some()) {
            break;
        }
        desk.wait(0.1);
    }
    let ends = |p: &mix_planner::planner::Planner| p.tracks[0].tempos.as_ref().and_then(|t| t.ends());
    assert_eq!(desk.with(|p, _| ends(p)), Some((140.0, 150.0)));
    desk.add("faster");
    desk.until("it is analysed", |p| !p.waves.is_empty());
    desk.click("fit");
    desk.shot("changes");
    let mix = desk.mix();
    let (clip, track) = (&mix.clips[0], &mix.clips[0].track);
    assert_eq!((track.bpm, clip.tempo_changes().len()), (140.0, 1));
    // The kicks of both parts are on the beats: 0.5 s into the first one, and 0.5 s into the second
    let beat = |own: f64| (track.even(own) - track.grid.unwrap()) / track.beat();
    let second = 0.5 + 160.0 * 60.0 / 140.0 + 1.0 + 0.5;
    for own in [0.5, 0.5 + 40.0 * 60.0 / 140.0, second, second + 160.0 * 0.4 / 2.0] {
        assert!((beat(own) - beat(own).round()).abs() < 0.03, "{} at {own}, {track:?}", beat(own));
    }
    // The mix is taken along, and no longer
    let place = sign(&mut desk, 0);
    desk.click_at(place);
    desk.shot("changes-menu");
    desk.choose("Take the mix along: 140 → 150");
    let along = desk.mix();
    assert!(along.clips[0].leads() && (along.bpm_at(along.total()) - 150.0).abs() < 1e-6);
    desk.shot("changes-along");
    desk.click_at(place);
    desk.choose("Keep the tempo of the mix");
    assert!(desk.mix().tempo_points().is_empty());
    desk.key("cmd-z");
    assert!(desk.mix().clips[0].leads());
    desk.key("cmd-z");
    // Only up to the change
    let place = sign(&mut desk, 0);
    desk.click_at(place);
    desk.choose("Play it only up to the change");
    assert!(desk.mix().clips[0].tempo_changes().is_empty() && desk.mix().total() < mix.total());
    desk.key("cmd-z");
    // One tempo by the user's word, and back
    let place = sign(&mut desk, 0);
    desk.click_at(place);
    desk.choose("It does not change: one tempo");
    let steady = desk.mix();
    assert!(steady.clips[0].track.tempos.0.is_empty() && steady.total() < mix.total());
    let on_it = desk.in_clip(0, 0.4, 60.0);
    desk.right_click_at(on_it);
    desk.choose("It does change its tempo on the way");
    assert_eq!(desk.mix().clips[0].track.tempos, track.tempos);
    desk.key("cmd-z");
    desk.key("cmd-z");
    assert!(crate::editing::same(&desk.mix(), &mix));
    // It is kept with the mix
    desk.click_at(place);
    desk.choose("Take the mix along: 140 → 150");
    let along = desk.mix();
    let mut desk = desk.reopen();
    desk.until("it is analysed again", |p| !p.waves.is_empty());
    assert!(crate::editing::same(&desk.mix(), &along));
}
