//! Places of a track that repeat, or are cut out.
use crate::desk::{Desk, Place};
use crate::editing::same;
use crate::playing::check_kicks;
use gpui::Modifiers;
use mix_planner::model::Loop;
use std::time::Instant;

pub const ALL: &[(&str, fn())] = &[("loops", loops), ("loop-goes-on", goes_on), ("loop-kicks", kicks), ("cuts", cuts)];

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
    let wide = bar * scale;
    // A line a third in
    let line = clip.track.lines(32).into_iter().map(|l| mix.to_mix(&clip, l)).find(|s| *s > clip.start + (clip.end - clip.start) / 3.0).unwrap();
    desk.zoom_to(scale, line);
    let lane = desk.with(|p, _| (p.view.height - 56.0) / 2.0);
    let from = desk.on_timeline(line, 24.0 + lane + 20.0 + 60.0);
    let from = (from.0 + 3.0, from.1);
    // LOOP, then over the bars: from inside of the first to inside of the third
    desk.click("loop");
    desk.hover(from);
    desk.shot("loop-pick");
    desk.hold(from, (2.0 * wide, 0.0), Modifiers::default());
    desk.shot("loop-held");
    assert_eq!(desk.mix().clips[1].start, mix.clips[1].start, "the track itself stays");
    desk.up((from.0 + 2.0 * wide, from.1), gpui::MouseButton::Left, 1);
    let first = the_loops(&mut desk, 1)[0];
    assert_eq!((first.beats, first.times), (12, 2));
    assert!((desk.mix().total() - mix.total() - 3.0 * bar).abs() < 1e-6);
    assert!((desk.mix().clips[2].start - mix.clips[2].start - 3.0 * bar).abs() < 1e-6, "what follows moves along");
    assert!(desk.with(|p, _| !p.looping.on && p.chosen_loop() == Some((1, 0))), "its buttons are there at once");
    desk.shot("loop");
    // Less, more, half, twice as long, away
    let press = |desk: &mut Desk, x: f64| {
        let (x, y) = on_strip(desk, 1, x);
        desk.click_at((x, y - 20.0));
        the_loops(desk, 1).first().map(|l| (l.beats, l.times))
    };
    let (x, y) = on_strip(&mut desk, 1, 66.0);
    desk.hover((x, y - 20.0));
    desk.shot("title-loop");
    let (fewer, more, half, twice, away) = (10.0, 66.0, 94.0, 175.0, 204.0);
    assert_eq!(press(&mut desk, more), Some((12, 3)));
    assert_eq!(press(&mut desk, more), Some((12, 4)));
    assert_eq!(press(&mut desk, fewer), Some((12, 3)));
    assert_eq!(press(&mut desk, twice), Some((24, 3)));
    assert_eq!(press(&mut desk, half), Some((12, 3)));
    // The last edge sets how often, the end of the first pass how long, the strip where
    let pass = 3.0 * wide;
    let end = on_strip(&mut desk, 1, 3.0 * pass - 2.0);
    desk.drag(end, (pass, 0.0));
    assert_eq!(the_loops(&mut desk, 1)[0].times, 4);
    let edge = on_strip(&mut desk, 1, pass);
    desk.drag(edge, (wide, 0.0));
    assert_eq!(the_loops(&mut desk, 1)[0].beats, 16);
    let strip = on_strip(&mut desk, 1, 2.5 * pass);
    desk.drag(strip, (2.0 * wide, 0.0));
    assert!((the_loops(&mut desk, 1)[0].at - first.at - 2.0 * clip.track.bar()).abs() < 1e-6);
    let looped = desk.mix();
    // The buttons go when something else is pressed, and come when the loop is
    let elsewhere = desk.in_clip(1, 0.95, 60.0);
    desk.click_at(elsewhere);
    assert_eq!(desk.with(|p, _| p.chosen_loop()), None);
    let strip = on_strip(&mut desk, 1, 100.0);
    desk.click_at((strip.0, strip.1 - 40.0));
    assert_eq!(desk.with(|p, _| p.chosen_loop()), Some((1, 0)));
    assert_eq!(press(&mut desk, away), None);
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &looped));
    // Kept with the mix
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &looped));
    let strip = on_strip(&mut desk, 1, 50.0);
    desk.double_click_at(strip);
    assert!(the_loops(&mut desk, 1).is_empty());
    desk.key("cmd-z");
    let strip = on_strip(&mut desk, 1, 50.0);
    desk.click_at(strip);
    desk.hover((5.0, 5.0));
    desk.key("backspace");
    assert!(the_loops(&mut desk, 1).is_empty());
    // By the key, a press alone takes one bar, and Escape gives it up
    desk.key("l");
    desk.key("escape");
    assert!(desk.with(|p, _| !p.looping.on));
    desk.click("fit");
    desk.key("l");
    let place = desk.in_clip(0, 0.4, 60.0);
    desk.click_at(place);
    assert_eq!(the_loops(&mut desk, 0)[0].beats, 4);
    desk.click("fit");
    desk.shot("loop-fit");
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
        p.mix.loop_bars(0, p.mix.bars_between(0, 20.0, 26.0, false).unwrap());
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
        let i = p.mix.loop_bars(0, p.mix.bars_between(0, p.head, p.head, false).unwrap()).unwrap();
        let shortest = p.mix.clips[0].loops[i].with_beats(1.0);
        assert!(p.mix.set_loop(0, i, shortest, false).is_some());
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
            let i = p.mix.loop_bars(0, p.mix.bars_between(0, 60.0, 61.0, false).unwrap()).unwrap();
            let l = p.mix.clips[0].loops[i].with_beats(beats).with_times(3.0);
            assert!(p.mix.set_loop(0, i, l, false).is_some());
            p.changed(cx);
        });
        check_kicks(&desk.mix(), 15.0);
        desk.with(|p, cx| p.remove_loop(0, 0, cx));
    }
}

/// Bars are dragged over and gone, with a fade of one bar where they were
fn cuts() {
    let mut desk = Desk::with_set("cuts", 3);
    let mix = desk.mix();
    let (bar, scale, clip) = (mix.bar(), 9.0, mix.clips[1].clone());
    let wide = bar * scale;
    let line = clip.track.lines(32).into_iter().map(|l| mix.to_mix(&clip, l)).find(|s| *s > clip.start + (clip.end - clip.start) / 3.0).unwrap();
    desk.zoom_to(scale, line);
    let lane = desk.with(|p, _| (p.view.height - 56.0) / 2.0);
    let from = desk.on_timeline(line, 24.0 + lane + 20.0 + 60.0);
    let from = (from.0 + 3.0, from.1);
    desk.click("cut out");
    desk.hold(from, (7.0 * wide, 0.0), Modifiers::default());
    desk.shot("cut-held");
    desk.up((from.0 + 7.0 * wide, from.1), gpui::MouseButton::Left, 1);
    let now = desk.mix();
    let cut = now.clips[1].cuts[0];
    assert_eq!((cut.beats, cut.fade), (32, 4));
    assert!((mix.total() - now.total() - 8.0 * bar).abs() < 1e-6 && desk.with(|p, _| !p.looping.on));
    assert!((now.to_track(&now.clips[1], line + 0.1) - mix.to_track(&clip, line + 8.0 * bar + 0.1)).abs() < 1e-6);
    let sign = desk.on_timeline(line, 24.0 + lane + 20.0 + lane - 12.0);
    desk.hover(sign);
    desk.shot("cut");
    check_kicks(&now, 15.0);

    // How loud it is around the place, beside the same music without a cut
    let mut part = mix_planner::score::Score::new(&now).parts().swap_remove(1);
    (part.at, part.fades) = (0.0, Vec::new());
    let sound = mix_planner::play::Player::render(vec![part]).unwrap();
    let rate = f64::from(mix_planner::play::RATE);
    let place = now.to_clock(line) - now.to_clock(now.clips[1].start);
    let loud = |from: f64, long: f64| {
        let s = &sound[(from * rate) as usize * 2..((from + long) * rate) as usize * 2];
        10.0 * (s.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / s.len() as f64).log10()
    };
    let around: Vec<f64> = [-2.0, -1.0, -0.5, 0.0, 1.0].map(|n| loud(place + n * bar, bar / 2.0)).to_vec();
    print!(" dB around the cut: {around:.1?}");
    assert!(around.iter().all(|a| *a > around[0].min(around[4]) - 3.0), "a hole: {around:?}");

    // Another fade, and back
    desk.click_at(sign);
    desk.shot("cut-menu");
    desk.choose("Fade over 2 bars");
    assert_eq!(desk.mix().clips[1].cuts[0].fade, 8);
    let edited = desk.mix();
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &edited), "kept with the mix");
    let sign = desk.on_timeline(line, 24.0 + lane + 20.0 + lane - 12.0);
    desk.click_at(sign);
    desk.choose("Put the 8 bars back");
    assert!(same(&desk.mix(), &mix));
    // The music goes on when something before it is cut out
    desk.with(|p, cx| p.seek(60.0, true, cx));
    desk.wait(0.3);
    let heard = |desk: &mut Desk| {
        desk.frame();
        desk.with(|p, _| p.mix.to_track(&p.mix.clips[0], p.head))
    };
    let (was, began) = (heard(&mut desk), Instant::now());
    desk.with(|p, cx| p.cut_out(0, p.mix.bars_between(0, 20.0, 26.0, false).unwrap(), cx));
    desk.wait(0.2);
    let off = heard(&mut desk) - was - began.elapsed().as_secs_f64() * desk.with(|p, _| p.mix.rate(&p.mix.clips[0].track));
    assert!(desk.with(|p, _| p.sound.is_playing()) && off.abs() < 0.15, "off by {off}");
}
