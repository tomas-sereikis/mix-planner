//! Places of a track that repeat.
use crate::desk::{Desk, Place};
use crate::editing::same;
use crate::playing::check_kicks;
use gpui::Modifiers;
use mix_planner::model::Loop;
use std::time::Instant;

pub const ALL: &[(&str, fn())] = &[("loops", loops), ("loop-goes-on", goes_on), ("loop-kicks", kicks)];

fn the_loops(desk: &mut Desk, j: usize) -> Vec<Loop> {
    desk.mix().clips[j].loops.clone()
}
/// On the strip of the only loop of clip j, so many pixels from its left edge
fn on_strip(desk: &mut Desk, j: usize, right: f64) -> Place {
    let mix = desk.mix();
    let (_, played, _) = mix.clips[j].heard_loops()[0];
    let lane = desk.with(|p, _| (p.view.height - 56.0) / 2.0);
    let (x, y) = desk.on_timeline(mix.from_played(&mix.clips[j], played), 24.0 + lane - 12.0 + if j % 2 == 1 { lane + 20.0 } else { 0.0 });
    (x + right, y)
}

fn loops() {
    let mut desk = Desk::with_set("loops", 4);
    let mix = desk.mix();
    let (bar, scale, clip) = (mix.bar(), 9.0, mix.clips[1].clone());
    let middle = (clip.start + clip.end) / 2.0;
    desk.zoom_to(scale, middle);
    desk.with(|p, cx| p.seek(middle, false, cx));
    desk.key("l");
    let first = the_loops(&mut desk, 1)[0];
    assert_eq!((first.beats, first.times), (16, 2));
    assert!((desk.mix().total() - mix.total() - 4.0 * bar).abs() < 1e-6);
    assert!((desk.mix().clips[2].start - mix.clips[2].start - 4.0 * bar).abs() < 1e-6, "what follows moves along");
    desk.shot("loop");
    // Its last edge sets how often, the end of the first pass how long, the strip where
    let pass = 4.0 * bar * scale;
    let end = on_strip(&mut desk, 1, 2.0 * pass - 2.0);
    desk.drag(end, (2.0 * pass, 0.0));
    assert_eq!(the_loops(&mut desk, 1)[0].times, 4);
    let strip = on_strip(&mut desk, 1, 2.5 * pass);
    desk.hover(strip);
    desk.shot("loop-touched");
    desk.drag(strip, (2.0 * bar * scale, 0.0));
    let moved = the_loops(&mut desk, 1)[0];
    assert!((moved.at - first.at - 2.0 * clip.track.bar()).abs() < 1e-6);
    // In the order of the buttons: half, twice, one less, one more, away
    let press = |desk: &mut Desk, x: f64| {
        let strip = on_strip(desk, 1, pass.min(200.0));
        desk.hover(strip);
        let (x, y) = on_strip(desk, 1, x);
        let button = (x, y - 16.0);
        desk.click_at(button);
        the_loops(desk, 1).first().map(|l| (l.beats, l.times))
    };
    assert_eq!(press(&mut desk, 9.0), Some((8, 4)));
    assert_eq!(press(&mut desk, 53.0), Some((16, 4)));
    assert_eq!(press(&mut desk, 71.0), Some((16, 3)));
    assert_eq!(press(&mut desk, 115.0), Some((16, 4)));
    let looped = desk.mix();
    assert_eq!(press(&mut desk, 133.0), None);
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &looped));
    // Kept with the mix
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &looped));
    let strip = on_strip(&mut desk, 1, 200.0);
    desk.double_click_at(strip);
    assert!(the_loops(&mut desk, 1).is_empty());
    desk.keys("cmd-z", 1);
    // The keys: at the playhead when the pointer is elsewhere
    desk.hover((5.0, 5.0));
    let mix = desk.mix();
    let inside = mix.to_mix(&mix.clips[1], moved.at) + 3.0;
    desk.with(|p, cx| p.seek(inside, false, cx));
    desk.key("backspace");
    assert!(the_loops(&mut desk, 1).is_empty());
    desk.key("cmd-z");
    desk.key("l");
    assert!(the_loops(&mut desk, 1).is_empty(), "L ends the loop it is in");
    // By the button of the track, as often as there is room, at its very start too
    desk.with(|p, cx| p.seek(0.0, false, cx));
    desk.click("fit");
    let button = desk.clip_button(0, 5);
    desk.click_at((button.0 - 21.0, button.1));
    assert_eq!(the_loops(&mut desk, 0).len(), 1, "from the button");
    desk.shot("loop-fit");
    // A whole transition over a loop, dragged with shift too
    let strip = on_strip(&mut desk, 0, 5.0);
    desk.drag_with(strip, (300.0, 0.0), Modifiers { shift: true, ..Modifiers::default() });
    let (track, at) = (desk.mix().clips[0].track.clone(), the_loops(&mut desk, 0)[0].at);
    assert!(at > 0.0 && track.phrases().iter().any(|p| (p - at).abs() < 1e-6));
}

/// What is heard goes on when a loop is set, changed and taken away
fn goes_on() {
    let mut desk = Desk::with_set("loop-goes-on", 2);
    desk.with(|p, cx| p.seek(60.0, true, cx));
    desk.settle();
    let heard = |desk: &mut Desk| {
        desk.frame();
        (desk.with(|p, _| p.mix.to_track(&p.mix.clips[0], p.head)), Instant::now())
    };
    let from = heard(&mut desk);
    let check = |desk: &mut Desk, what: &str| {
        desk.wait(0.1);
        let now = heard(desk);
        let off = now.0 - from.0 - now.1.duration_since(from.1).as_secs_f64() * desk.with(|p, _| p.mix.rate(&p.mix.clips[0].track));
        assert!(desk.with(|p, _| p.sound.is_playing()) && off.abs() < 0.15, "{what}: off by {off}");
    };
    // One that is over already: the playhead moves along with the music
    desk.with(|p, cx| {
        p.mix.add_loop(0, 20.0);
        p.changed(cx);
    });
    let more = desk.mix().total();
    check(&mut desk, "a loop before");
    desk.with(|p, cx| p.change_loop(0, 0, p.mix.clips[0].loops[0].with_times(6.0), cx));
    assert!(desk.mix().total() > more);
    check(&mut desk, "more of it");
    desk.with(|p, cx| p.remove_loop(0, 0, cx));
    check(&mut desk, "none");
    // Around what is heard, and it comes back to the start
    let l = desk.with(|p, cx| {
        let i = p.mix.add_loop(0, p.head).unwrap();
        let shortest = p.mix.clips[0].loops[i].with_beats(1.0);
        assert!(p.mix.set_loop(0, i, shortest, false));
        p.changed(cx);
        p.mix.clips[0].loops[i]
    });
    let track = desk.mix().clips[0].track.clone();
    let start = desk.with(|p, _| p.mix.to_mix(&p.mix.clips[0], l.at));
    desk.with(|p, cx| p.seek(start + 0.1, true, cx));
    desk.wait(1.2);
    let place = heard(&mut desk).0;
    assert!((l.at..l.at + track.beat()).contains(&place), "{place} is not in the beat from {}", l.at);
}

/// The kicks of both tracks still meet after a loop, whatever its length
fn kicks() {
    let mut desk = Desk::with_set("loop-kicks", 2);
    for beats in [1.0, 16.0] {
        desk.with(|p, cx| {
            let i = p.mix.add_loop(0, p.mix.clips[0].start + 60.0).unwrap();
            let l = p.mix.clips[0].loops[i].with_beats(beats).with_times(3.0);
            assert!(p.mix.set_loop(0, i, l, false));
            p.changed(cx);
        });
        check_kicks(&desk.mix(), 15.0);
        desk.with(|p, cx| p.remove_loop(0, 0, cx));
    }
}
