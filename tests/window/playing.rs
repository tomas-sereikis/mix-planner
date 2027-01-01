use crate::desk::Desk;
use gpui::{point, px, MouseButton, ScrollDelta, ScrollEvent};
use mix_planner::model::{Edge, LevelName, Mix};
use mix_planner::planner::{Moved, Sound};
use mix_planner::play::{Player, RATE};
use mix_planner::score::Score;
use std::time::Instant;

pub const ALL: &[(&str, fn())] = &[
    ("anywhere", anywhere),
    ("goes-on", goes_on),
    ("aside", aside),
    ("master", master),
    ("kicks", kicks),
    ("kicks-in-a-curve", kicks_in_a_curve),
    ("long", long),
    ("playhead", playhead),
];

fn plays(desk: &mut Desk) -> bool {
    desk.with(|p, _| p.sound.is_playing())
}
fn head(desk: &mut Desk) -> f64 {
    desk.with(|p, _| p.head)
}

fn anywhere() {
    let mut desk = Desk::with_set("anywhere", 3);
    let ruler = |desk: &mut Desk, x: f64| (x, desk.on_timeline(0.0, 10.0).1);
    let place = ruler(&mut desk, 400.0);
    desk.click_at(place);
    assert!(!plays(&mut desk));
    let place = ruler(&mut desk, 500.0);
    desk.double_click_at(place);
    assert!(plays(&mut desk));
    let from = head(&mut desk);
    desk.wait(1.0);
    let went = head(&mut desk) - from;
    assert!((0.8..1.3).contains(&went), "{went} in a second");
    let place = desk.in_clip(0, 0.2, 60.0);
    desk.click_at(place);
    assert!(plays(&mut desk) && head(&mut desk) < from);
    // A slow press on the ruler: the playhead must not run back to where it was before the button is let go
    let place = ruler(&mut desk, 700.0);
    desk.down(place, MouseButton::Left, 1);
    desk.wait(0.4);
    let held = head(&mut desk);
    assert!(held > from + 10.0);
    desk.up(place, MouseButton::Left, 1);
    let jumped = head(&mut desk) - held;
    assert!((-0.01..1.0).contains(&jumped), "{jumped}");
    desk.key("space");
    assert!(!plays(&mut desk));

    desk.click("preview");
    let start = desk.mix().clips[1].start;
    assert!(plays(&mut desk) && head(&mut desk) < start);
    // The playhead comes in from the right: the view never runs backwards
    desk.key("space");
    desk.zoom_to(40.0, start - 50.0);
    desk.with(|p, cx| p.seek(p.mix.clips[1].start - 20.0, true, cx));
    desk.wait(1.5);
    // Runs smoothly: the playhead stays in the middle while the view moves in every frame
    let mut was = desk.with(|p, _| p.view.scroll);
    for _ in 0..40 {
        desk.wait(0.016);
        let (scroll, off) = desk.with(|p, _| (p.view.scroll, p.view.x_of(p.head) - p.view.width / 2.0));
        assert!((0.0..40.0).contains(&(scroll - was)) && off.abs() < 40.0, "a step of {}, {off} from the middle", scroll - was);
        was = scroll;
    }
    let scroll = |desk: &mut Desk| {
        desk.send(ScrollEvent { position: point(px(700.0), px(150.0)), delta: ScrollDelta::Pixels(point(px(-1800.0), px(0.0))), ..ScrollEvent::default() });
    };
    desk.hover((700.0, 150.0));
    scroll(&mut desk);
    let away = desk.with(|p, _| p.view.scroll);
    desk.wait(0.5);
    assert_eq!(desk.with(|p, _| (p.view.scroll, p.view.away, p.view.follow)), (away, true, true), "not pulled back");
    desk.click("follow");
    desk.wait(0.1);
    let x = desk.with(|p, _| p.view.x_of(p.head) - p.view.width / 2.0);
    assert!(x.abs() < 40.0 && plays(&mut desk));
    desk.click("follow");
    assert!(desk.with(|p, _| !p.view.follow) && plays(&mut desk));
}

/// The music plays on while the mix is edited
fn goes_on() {
    let mut desk = Desk::with_set("goes-on", 3);
    let (mix, scale) = (desk.mix(), desk.with(|p, _| p.view.scale));
    let bar = mix.bar();
    desk.with(|p, cx| p.seek(p.mix.clips[1].start - 30.0, true, cx));
    desk.settle();
    let heard = |desk: &mut Desk| {
        desk.frame();
        (desk.with(|p, _| p.mix.to_track(&p.mix.clips[0], p.head)), Instant::now())
    };
    let from = heard(&mut desk);
    let check = |desk: &mut Desk, what: &str| {
        desk.wait(0.1);
        let now = heard(desk);
        let off = now.0 - from.0 - now.1.duration_since(from.1).as_secs_f64();
        assert!(plays(desk) && off.abs() < 0.15, "{what}: off by {off}");
    };
    let grip = desk.in_clip(1, 0.5, 60.0);
    desk.drag(grip, (4.0 * bar * scale, 0.0));
    assert_ne!(desk.mix().clips[1].start, mix.clips[1].start);
    check(&mut desk, "sliding");
    let edge = desk.edge(0, Edge::End);
    desk.drag(edge, (-4.0 * bar * scale, 0.0));
    check(&mut desk, "cutting");
    desk.overlap(1, 16.0);
    check(&mut desk, "the length of a transition");
    let (place, _) = desk.level(1, LevelName::InFrom);
    desk.drag(place, (0.0, -20.0));
    check(&mut desk, "a volume");
    desk.key("cmd-z");
    check(&mut desk, "undo");
    let place = desk.clip_button(2, 0);
    desk.click_at(place);
    assert_eq!(desk.mix().clips.len(), 2);
    check(&mut desk, "removing another track");
}

/// Quick listening takes over from the mix and gives it back
fn aside() {
    let mut desk = Desk::with_set("aside", 2);
    desk.key("space");
    assert!(plays(&mut desk));
    desk.click("cover 1");
    assert!(!plays(&mut desk) && desk.with(|p, _| p.sound.listened_share().is_some()));
    desk.key("down");
    assert_eq!(desk.with(|p, _| (p.list.current, p.sound.listened().cloned() == p.current_file())), (2, true));
    desk.key("space");
    assert!(plays(&mut desk));
    desk.key("space");
    assert!(desk.with(|p, _| matches!(p.sound.state, Sound::Silent)));
}

fn master() {
    let mut desk = Desk::with_set("master", 2);
    let set = |desk: &mut Desk, text: &str| {
        let place = desk.place("tempo");
        desk.click_at(place);
        desk.key("backspace");
        desk.type_text(text);
        desk.key("enter");
    };
    let bpm = desk.mix().bpm();
    set(&mut desk, "145");
    assert_eq!((desk.mix().bpm(), desk.mix().clips[1].overlap), (145.0, 32.0));
    desk.click("faster");
    assert_eq!(desk.mix().bpm(), 145.5);
    set(&mut desk, "");
    assert_eq!(desk.mix().bpm(), bpm, "empty: the tempo of the first track");
    desk.key("space");
    (0..3).for_each(|_| desk.click("faster"));
    desk.skip(0.5);
    assert!(plays(&mut desk) && (desk.mix().bpm() - bpm - 1.5).abs() < 0.01, "{} {}", desk.with(|p, _| p.message.clone()), desk.mix().bpm());
}

/// Has Rust render a clip played flat, and measures how many ms its kicks are after the master beat
fn lateness(mix: &Mix, j: usize) -> f64 {
    let mut part = Score::new(mix).parts().swap_remove(j);
    (part.at, part.fades) = (0.0, Vec::new());
    let sound = Player::render(vec![part]).unwrap();
    // The mids, where the attack of a kick is
    let (w, q) = (std::f64::consts::TAU * 500.0 / f64::from(RATE), 0.5);
    let (alpha, cos) = (w.sin() / (2.0 * q), w.cos());
    let (mut x, mut y) = ([0.0; 2], [0.0; 2]);
    const HOP: usize = 128;
    let mut levels = Vec::new();
    let mut power = 0.0;
    for (i, frame) in sound.chunks(2).enumerate() {
        let new = f64::from(frame[0] + frame[1]) / 2.0;
        let out = (alpha * new - alpha * x[1] + 2.0 * cos * y[0] - (1.0 - alpha) * y[1]) / (1.0 + alpha);
        (x, y) = ([new, x[0]], [out, y[0]]);
        power += out * out;
        if i % HOP == HOP - 1 {
            levels.push(((power / HOP as f64).sqrt() + 0.01).ln());
            power = 0.0;
        }
    }
    let (start, beat) = (mix.to_clock(mix.clips[j].start), 60.0 / mix.bpm());
    let mut bins = [0.0; 200];
    for i in 3..levels.len() {
        let phase = (mix.from_clock(start + (i * HOP) as f64 / f64::from(RATE)) / beat).rem_euclid(1.0);
        bins[(phase * 200.0) as usize % 200] += (levels[i] - levels[i - 3]).max(0.0);
    }
    let around = |i: usize| (0..5).map(|k| bins[(i + 198 + k) % 200]).sum::<f64>();
    let most = (0..200).max_by(|&a, &b| around(a).total_cmp(&around(b))).unwrap();
    let share = (most as f64 + 0.5) / 200.0;
    (if share > 0.5 { share - 1.0 } else { share }) * beat * 1000.0
}
pub fn check_kicks(mix: &Mix, most: f64) {
    let late: Vec<f64> = std::thread::scope(|s| {
        let all: Vec<_> = (0..mix.clips.len()).map(|j| s.spawn(move || lateness(mix, j))).collect();
        all.into_iter().map(|l| l.join().unwrap()).collect()
    });
    let spread = late.iter().copied().fold(f64::MIN, f64::max) - late.iter().copied().fold(f64::MAX, f64::min);
    print!("kicks, ms from the beat: {late:.0?}");
    assert!(spread <= most, "{late:?}");
}

/// Kicks of tracks with other tempos fall on one beat, and a transition made ready starts at once
fn kicks() {
    let mut desk = Desk::with_set("kicks", 3);
    check_kicks(&desk.mix(), 15.0);
    desk.with(|p, cx| p.seek(p.mix.clips[1].start + 1.0, false, cx));
    desk.skip(0.5);
    desk.wait(6.0);
    let began = Instant::now();
    desk.key("space");
    assert!(plays(&mut desk) && began.elapsed().as_secs_f64() < 0.7, "{:?}", began.elapsed());
}
fn kicks_in_a_curve() {
    let mut desk = Desk::with_set("kicks-in-a-curve", 2);
    desk.add("the sound of e (extended");
    desk.with(|p, cx| {
        let start = p.mix.clips[1].start;
        for (second, bpm) in [(start - 20.0, 150.0), (start + 25.0, 139.0), (p.mix.clips[2].start + 20.0, 144.0)] {
            let point = p.mix.add_tempo(second).unwrap();
            p.mix.set_tempo(point, point.second, bpm);
        }
        p.changed(cx);
    });
    check_kicks(&desk.mix(), 12.0);
}

/// Few tracks of a long set are in the memory, and it is quick to draw
fn long() {
    let mut desk = Desk::new("long");
    let files: Vec<String> = desk.with(|p, _| {
        let fits =
            |t: &&mix_planner::music::library::Track| t.bpm.is_some_and(|b| b > 135.0 && b < 150.0) && !t.key.is_empty() && !t.file.contains("/OldLibrary/");
        p.tracks.iter().filter(fits).take(20).map(|t| t.file.clone()).collect()
    });
    for (i, file) in files.iter().enumerate() {
        desk.with(|p, cx| p.add(file, i, cx));
    }
    desk.settle();
    desk.click("fit");
    // While it plays only the timeline and the bar are drawn; the list too when it has changed
    let cost = |desk: &mut Desk, list: bool| {
        let mut times: Vec<f64> = (0..60)
            .map(|_| {
                let began = Instant::now();
                desk.with(|_, cx| if list { cx.notify() } else { cx.emit(Moved) });
                desk.frame();
                began.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[30]
    };
    let (playing, everything) = (cost(&mut desk, false), cost(&mut desk, true));
    print!("{playing:.1} ms a frame, {everything:.1} with the list");
    assert!(playing < 12.0 && everything < 24.0);
    desk.shot("long");
    desk.with(|p, cx| p.seek(p.mix.clips[9].start + 5.0, true, cx));
    desk.wait(1.5);
    let held = desk.with(|p, _| p.held_tracks());
    assert!(plays(&mut desk) && held <= 4, "{held}");
}

/// The playhead keeps its place in the music, and is never lost from sight
fn playhead() {
    let mut desk = Desk::with_set("playhead", 4);
    desk.zoom_to(14.0, 0.0);
    let under = |desk: &mut Desk| desk.with(|p, _| p.mix.to_track(&p.mix.clips[1], p.head));
    let start = desk.mix().clips[1].start;
    desk.with(|p, cx| p.seek(start + 90.0, false, cx));
    let was = under(&mut desk);
    let check = |desk: &mut Desk, what: &str| {
        let off = under(desk) - was;
        assert!(off.abs() < 1e-6, "{what}: moved by {off} s of the music");
    };
    let bars = |p: &mix_planner::planner::Planner, from: f64, to: f64| p.mix.bars_between(1, start + from, start + to, false).unwrap();
    desk.with(|p, cx| p.loop_bars(1, bars(p, 30.0, 35.0), cx));
    check(&mut desk, "a loop before it");
    desk.with(|p, cx| p.cut_out(1, bars(p, 2.0, 14.0), cx));
    check(&mut desk, "a cut before it");
    desk.overlap(1, 16.0);
    check(&mut desk, "another overlap");
    desk.with(|p, cx| p.remove(0, cx));
    assert!((desk.with(|p, _| p.mix.to_track(&p.mix.clips[0], p.head)) - was).abs() < 1e-6, "a track before it is gone");
    for what in ["the track is back", "the overlap is back", "the cut is undone", "the loop is undone"] {
        desk.key("cmd-z");
        check(&mut desk, what);
    }
    // Out of sight there is a sign that leads back, at either side
    let x = |desk: &mut Desk| desk.with(|p, _| (p.view.x_of(p.head), p.view.width));
    for (to, left) in [(0.0, false), (1e6, true)] {
        desk.with(|p, cx| {
            p.view.scroll_to(to, p.mix.total());
            cx.notify();
        });
        desk.settle();
        let (at, width) = x(&mut desk);
        assert!(if left { at < 0.0 } else { at > width });
        desk.shot(if left { "playhead-left" } else { "playhead-right" });
        let (origin, head) = desk.with(|p, _| (f64::from(p.view.origin.x), p.head));
        let y = desk.on_timeline(0.0, 10.0).1;
        desk.click_at((origin + if left { 20.0 } else { width - 20.0 }, y));
        let (at, width) = x(&mut desk);
        assert!((at - width / 2.0).abs() < 2.0 && desk.with(|p, _| p.head) == head, "{at}");
    }
}
