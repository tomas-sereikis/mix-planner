use crate::desk::Desk;
use gpui::{point, px, Modifiers, MouseButton, PinchEvent, ScrollDelta, ScrollEvent, TouchPhase};
use mix_planner::model::{Edge, LevelName, Mix};
use mix_planner::planner::Moved;
use std::time::Instant;

pub const ALL: &[(&str, fn())] = &[
    ("sliding", sliding),
    ("cutting", cutting),
    ("far", far),
    ("levels", levels),
    ("tempo", tempo),
    ("volume", volume),
    ("key-line", key_line),
    ("beats", beats),
    ("clip-buttons", clip_buttons),
    ("zoom", zoom),
    ("steady", steady),
    ("tiles", tiles),
    ("bar", bar),
];

/// Everything but the numbers clips are known by, which undo gives anew
pub fn same(a: &Mix, b: &Mix) -> bool {
    let plain = |m: &Mix| {
        let mut m = m.clone();
        m.clips.iter_mut().for_each(|c| c.id = 0);
        m.layout();
        m
    };
    plain(a) == plain(b)
}
fn shift() -> Modifiers {
    Modifiers { shift: true, ..Modifiers::default() }
}

fn sliding() {
    let mut desk = Desk::with_set("sliding", 4);
    let mix = desk.mix();
    let (bar, scale) = (mix.bar(), 6.0);
    desk.zoom_to(scale, mix.clips[1].start);
    let grip = desk.in_clip(1, 0.5, 60.0);
    desk.drag(grip, (bar * scale + 2.0, 0.0));
    let now = desk.mix();
    assert!((now.clips[1].start - mix.clips[1].start - bar).abs() < 1e-6 && now.off_by(1) == 4);
    desk.drag_with(grip, (6.0 * bar * scale, 0.0), shift());
    let now = desk.mix();
    assert!((now.clips[1].start - mix.clips[1].start - 8.0 * bar).abs() < 1e-6 && now.off_by(1) == 0);
    desk.keys("cmd-z", 2);
    let undone = desk.mix();
    for (a, b) in undone.clips.iter().zip(&mix.clips) {
        assert_eq!((a.from, a.to, a.start, a.overlap, a.swap, a.trimmed), (b.from, b.to, b.start, b.overlap, b.swap, b.trimmed), "undone");
    }

    let swap = desk.swap(1);
    desk.drag(swap, (bar * scale, 0.0));
    let moved = (desk.mix().clips[1].swap - mix.clips[1].swap) * mix.clips[1].overlap;
    assert!((moved - 1.0).abs() < 1e-6, "the swap moved by {moved} bars");
    let place = desk.in_clip(1, 0.6, 60.0);
    desk.click_at(place);
    desk.overlap(1, 16.0);
    assert_eq!(desk.mix().clips[1].overlap, 16.0);
}

fn cutting() {
    let mut desk = Desk::with_set("cutting", 4);
    let mix = desk.mix();
    let (bar, scale) = (mix.bar(), 6.0);
    desk.zoom_to(scale, mix.clips[1].start);
    let taken = desk.edge(1, Edge::Start);
    let by = 16.0 * bar * scale;
    desk.hold(taken, (by, 0.0), Modifiers::default());
    let held = desk.edge(1, Edge::Start);
    assert!((held.0 - taken.0 - by).abs() < 3.0, "the edge follows the pointer");
    desk.up((taken.0 + by, taken.1), MouseButton::Left, 1);
    let left = desk.edge(1, Edge::Start);
    assert!((left.0 - held.0).abs() < 3.0, "and stays there");
    desk.key("cmd-z");
    desk.zoom_to(scale, mix.clips[1].start);
    let end = desk.edge(0, Edge::End);
    desk.drag(end, (-8.0 * bar * scale, 0.0));
    let now = desk.mix();
    assert!((now.clips[0].end - mix.clips[0].end + 8.0 * bar).abs() < 1e-6);
    assert!((now.clips[1].start - mix.clips[1].start).abs() < 1e-6, "the next track stays where it was");
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &mix));

    let into = |desk: &mut Desk, share: f64| {
        let clip = desk.mix().clips[1].clone();
        desk.with(|p, cx| p.seek(clip.start + share * (clip.end - clip.start), false, cx));
    };
    into(&mut desk, 0.4);
    desk.key("i");
    let now = desk.mix();
    assert!(now.clips[1].from > mix.clips[1].from + 30.0);
    assert!((desk.with(|p, _| p.head) - now.clips[1].start).abs() < 0.01);
    into(&mut desk, 0.7);
    desk.key("o");
    let now = desk.mix();
    assert!(now.clips[1].to < mix.clips[1].to - 20.0);
    assert!((1..4).all(|j| now.off_by(j) == 0));
    assert!(now.clips[2].start >= now.clips[0].end - 1e-6 && now.clips[2].overlap > 0.0, "never three tracks at once");
    desk.keys("cmd-z", 2);
    assert!(same(&desk.mix(), &mix));
}

/// A track cut at its start can be moved far over the one before it
fn far() {
    let mut desk = Desk::with_set("far", 4);
    let clip = desk.mix().clips[1].clone();
    desk.with(|p, cx| p.seek(clip.start + 0.6 * (clip.end - clip.start), false, cx));
    desk.key("i");
    desk.click("fit");
    let mix = desk.mix();
    let (scale, away) = (desk.with(|p, _| p.view.scale), mix.clips[1].start - 20.0);
    let grip = desk.in_clip(1, 0.5, 60.0);
    desk.drag(grip, (-away * scale, 0.0));
    let now = desk.mix();
    assert!((now.clips[1].start - 20.0).abs() < 2.0);
    assert!(now.clips[0].to < mix.clips[0].to && now.clips[0].end <= now.clips[1].end + 1e-6, "the first track makes room");
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &mix));
}

fn levels() {
    let mut desk = Desk::with_set("levels", 4);
    // The timeline is made higher by its lower edge
    let splitter = desk.place("splitter");
    desk.drag(splitter, (0.0, 170.0));
    let mix = desk.mix();
    desk.zoom_to(9.0, mix.clips[1].start);
    let volume = |desk: &mut Desk, name| desk.mix().clips[1].levels[3].get(name);
    for (name, down, expected) in
        [(LevelName::OutLevel, 0.6, 0.4), (LevelName::InLevel, 0.2, 0.8), (LevelName::OutTo, -0.2, 0.2), (LevelName::InFrom, -0.3, 0.3)]
    {
        let (place, room) = desk.level(1, name);
        desk.drag(place, (0.0, down * room));
        assert!((volume(&mut desk, name) - expected).abs() < 1e-6, "{name:?}: {}", volume(&mut desk, name));
    }
    desk.shot("levels");
    desk.click("HIGH");
    let (place, room) = desk.level(1, LevelName::InFrom);
    desk.drag(place, (0.0, 0.5 * room));
    let levels = desk.mix().clips[1].levels;
    assert!((levels[2].in_from - 0.5).abs() < 1e-6 && (levels[3].in_from - 0.3).abs() < 1e-6, "the volume is left alone");
    desk.click("VOLUME");
    let (place, _) = desk.level(1, LevelName::InLevel);
    desk.double_click_at(place);
    assert_eq!(volume(&mut desk, LevelName::InLevel), 1.0);
    desk.keys("cmd-z", 6);
    assert!(same(&desk.mix(), &mix));
}

fn tempo() {
    let mut desk = Desk::with_set("tempo", 4);
    desk.click("tempo line");
    let mix = desk.mix();
    let bpm = mix.bpm();
    let points = |desk: &mut Desk| desk.mix().tempo_points().iter().map(|p| (p.second, p.point.bpm)).collect::<Vec<_>>();
    // Without a point the line is straight
    let y = desk.with(|p, _| {
        let (x, height) = (p.view.width / 3.0, p.view.height as i64);
        let on: Vec<i64> = (24..height).filter(|&y| p.is_on_tempo_line(x, y as f64)).collect();
        f64::from(p.view.origin.y) + (on[0] + on[on.len() - 1]) as f64 / 2.0
    });
    desk.click_at((300.0, y));
    desk.click_at((700.0, y));
    let near = |a: f64, b: f64| (a - b).abs() < 0.05;
    assert!(points(&mut desk).len() == 2 && points(&mut desk).iter().all(|p| near(p.1, bpm)), "{:?}", points(&mut desk));
    let second = points(&mut desk)[1].0;
    let (x, _) = desk.on_timeline(second, 0.0);
    desk.drag((x, y), (0.0, 40.0));
    let now = points(&mut desk);
    assert!(near(now[0].1, bpm) && now[1].1 < bpm - 5.0, "{now:?}");
    let changed = desk.mix();
    let mut without = changed.clone();
    without.clips.iter_mut().for_each(|c| c.tempo.clear());
    assert!(same(&without, &mix), "nothing moved in beats");
    assert!(changed.to_clock(changed.total()) > changed.total() + 5.0, "but it takes longer");
    desk.with(|p, cx| p.seek(second, false, cx));
    desk.shot("tempo");
    desk.click("faster");
    assert_eq!(desk.mix().bpm(), bpm, "the line is where the tempo is changed now");
    // The start only goes up and down
    let start = desk.on_timeline(0.0, 0.0).0;
    desk.drag((start, y), (20.0, 30.0));
    let first = points(&mut desk)[0];
    assert!(first.0 == 0.0 && first.1 < bpm - 3.0, "{first:?}");
    let last = points(&mut desk)[2];
    let (x, bottom) = desk.on_timeline(last.0, 0.0);
    let y_now = desk.with(|p, _| (24..p.view.height as i64).find(|&y| p.is_on_tempo_point(x, y as f64))).unwrap() as f64 + 7.0;
    desk.double_click_at((x, bottom + y_now));
    assert_eq!(points(&mut desk).len(), 2);
    desk.keys("cmd-z", 5);
    assert!(points(&mut desk).is_empty());
    desk.click_at((start, y));
    assert!(points(&mut desk).is_empty(), "touching the start adds nothing");
}

fn clip_buttons() {
    let mut desk = Desk::with_set("clip-buttons", 4);
    let (mix, titles) = (desk.mix(), desk.titles());
    // From the right: × ≈ ☰ ⇥ ⇤ ▶ ◀
    let press = |desk: &mut Desk, j: usize, button: usize| {
        let place = desk.clip_button(j, button);
        desk.click_at(place);
    };
    press(&mut desk, 1, 5);
    let moved = (desk.mix().clips[1].from - mix.clips[1].from) / mix.clips[1].track.bar();
    assert!((moved.rem_euclid(8.0) - 1.0).abs() < 0.05, "the grid moved by {moved} bars");
    desk.shot("clip-buttons");
    for button in 0..8 {
        let place = desk.clip_button(1, button);
        desk.hover(place);
        desk.shot(&format!("title-{button}"));
    }
    desk.click("undo");
    assert!(same(&desk.mix(), &mix), "the grid is undone too");
    desk.click("redo");
    assert!(((desk.mix().clips[1].from - mix.clips[1].from) / mix.clips[1].track.bar() - moved).abs() < 1e-6);
    press(&mut desk, 1, 3);
    assert_eq!(desk.titles()[2], titles[1]);
    press(&mut desk, 2, 0);
    assert!(!desk.titles().contains(&titles[1]));
    press(&mut desk, 0, 1);
    assert_eq!(desk.with(|p, _| p.list.alike.as_ref().map(|a| a.title.clone())), Some(titles[0].clone()));
}

fn zoom() {
    let mut desk = Desk::with_set("zoom", 4);
    let place = desk.in_clip(2, 0.3, 60.0);
    let position = point(px(place.0 as f32), px(place.1 as f32));
    let x = f64::from(position.x);
    let look = |desk: &mut Desk| desk.with(|p, _| (p.view.scale, p.view.second_at(x)));
    for pinch in [true, false] {
        desk.click("fit");
        let before = look(&mut desk);
        for _ in 0..30 {
            if pinch {
                desk.send(PinchEvent { position, delta: 0.06, modifiers: Modifiers::default(), phase: TouchPhase::Moved });
            } else {
                let modifiers = Modifiers { platform: true, ..Modifiers::default() };
                desk.send(ScrollEvent { position, delta: ScrollDelta::Pixels(point(px(0.0), px(6.0))), modifiers, ..ScrollEvent::default() });
            }
            let now = look(&mut desk);
            assert!((now.1 - before.1).abs() * now.0 < 1.5, "it stays under the pointer");
        }
        assert!(look(&mut desk).0 > before.0 * 5.0);
    }
    let scroll = desk.with(|p, _| p.view.scroll);
    desk.send(ScrollEvent { position, delta: ScrollDelta::Pixels(point(px(-120.0), px(0.0))), ..ScrollEvent::default() });
    assert!((desk.with(|p, _| p.view.scroll) - scroll - 120.0).abs() < 0.01);

    // Milliseconds of the processor for a frame of the whole window
    for scale in [2.0, 8.0, 60.0] {
        desk.zoom_to(scale, 0.0);
        let mut times: Vec<f64> = (0..60)
            .map(|_| {
                let started = Instant::now();
                desk.with(|p, cx| {
                    p.view.scroll += 3.0;
                    cx.emit(Moved);
                });
                desk.frame();
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        print!("{scale} px/s: {:.1} ms, at worst {:.1}; ", times[30], times[58]);
    }
}

/// While the view runs along the picture only moves: waves and lines go by whole pixels and all together
fn steady() {
    let mut desk = Desk::with_set("steady", 2);
    desk.hover((700.0, 700.0));
    let second = desk.mix().clips[1].start;
    for scale in [6.0, 47.3] {
        desk.zoom_to(scale, second);
        let mut last = None;
        for step in 0..20 {
            desk.with(|p, cx| {
                p.view.scroll += 0.37;
                cx.emit(Moved);
            });
            let now = desk.picture();
            // Until the pictures of the waves are made
            if step < 8 {
                continue;
            }
            // The waveform of the upper track, without the title line and what stands still at the edges
            let (rows, columns) = (180..330, 600..1300);
            if let Some(last) = last.replace(now.clone()) {
                let off = |shift: u32| -> usize {
                    rows.clone()
                        .flat_map(|y| columns.clone().map(move |x| (x, y)))
                        .filter(|&(x, y)| now.get_pixel(x, y) != last.get_pixel(x + shift, y))
                        .count()
                };
                let least = (0..4).map(off).min().unwrap();
                assert_eq!(least, 0, "at {scale} px/s {least} pixels changed");
            }
        }
    }
}

/// Everything in the bar stays in the window, also with two tracks playing
fn bar() {
    let desk = Desk::with_set("bar", 4);
    let mut desk = desk.reopen();
    for width in [2200.0, 1890.0, 1870.0, 1750.0, 1730.0, 1512.0, 1480.0, 1300.0, 1180.0] {
        let data = std::mem::take(&mut desk.data);
        drop(desk);
        desk = Desk::open(data, width);
        let clip = desk.mix().clips[1].clone();
        desk.with(|p, cx| p.seek(clip.start + 5.0, false, cx));
        desk.settle();
        desk.shot(&format!("bar-{width}"));
        let last = desk.find("tempo line").unwrap();
        assert!(f64::from(last.right()) <= f64::from(width), "{width}: the bar ends at {:?}", last.right());
        let (preview, fit) = (desk.find("preview").unwrap(), desk.find("fit").unwrap());
        assert!(preview.right() <= fit.left(), "{width}: the bar runs over itself");
    }
}

/// The waves drawn once and moved look like those drawn anew
fn tiles() {
    let mut desk = Desk::with_set("tiles", 2);
    let second = desk.mix().clips[1].start;
    for scale in [3.3, 9.0, 47.0] {
        desk.zoom_to(scale, second);
        // Another scale and back: drawn anew
        let show = |desk: &mut Desk, scale: f64| {
            desk.with(|p, cx| {
                p.view.scale = scale;
                cx.emit(Moved);
            });
            desk.picture()
        };
        show(&mut desk, scale * 1.5);
        let anew = show(&mut desk, scale);
        (0..12).for_each(|_| drop(show(&mut desk, scale)));
        let once = show(&mut desk, scale);
        let far = |(a, b): (&u8, &u8)| i32::from(a.abs_diff(*b));
        let differ = anew.iter().zip(once.iter()).filter(|p| far((p.0, p.1)) > 40).count();
        // The tips of single kicks are smoothed a little differently; a wave off by a pixel would be thousands
        assert!(differ < 200, "at {scale} {differ} pixels differ");
    }
}

/// Tracks are brought to one loudness, heard and changed by hand
fn volume() {
    let mut desk = Desk::with_set("volume", 3);
    desk.until("analysed", |p| p.mix.clips.iter().all(|c| c.track.loudness.is_some()));
    let mix = desk.mix();
    // One that is very quiet is turned up only so far
    let even: Vec<f64> = mix.clips.iter().filter(|c| c.matching() < 6.0).map(|c| c.track.loudness.unwrap() + c.decibels()).collect();
    assert!(even.windows(2).all(|e| (e[0] - e[1]).abs() < 1e-9), "{even:?}");
    // As it is really played
    let loud = |mix: &Mix, j: usize| {
        let mut part = mix_planner::score::Score::new(mix).parts().swap_remove(j);
        (part.at, part.fades) = (0.0, Vec::new());
        let data = mix_planner::play::Player::render(vec![part]).unwrap();
        mix_planner::music::loudness::of_loud_parts(&mix_planner::music::audio::Pcm { rate: mix_planner::play::RATE, data }).unwrap()
    };
    let heard: Vec<f64> = (0..3).map(|j| loud(&mix, j)).collect();
    print!("LUFS {:.1?}, played {heard:.1?}", mix.clips.iter().map(|c| c.track.loudness.unwrap()).collect::<Vec<_>>());
    assert!(heard.iter().all(|h| (h - heard[0]).abs() < 0.6), "{heard:?}");

    // The sign in the title line: dragged, pressed, and set back
    let sign = |desk: &mut Desk| {
        let x = desk.with(|p, _| p.key_places.iter().find(|k| k.0 == mix_planner::planner::Hit::Volume(1)).map(|k| (k.1 + k.2) / 2.0).unwrap());
        let (_, y) = desk.in_clip(1, 0.5, 10.0);
        (desk.with(|p, _| f64::from(p.view.origin.x)) + x, y)
    };
    let by_hand = |desk: &mut Desk| desk.mix().clips[1].volume;
    let place = sign(&mut desk);
    desk.hover(place);
    desk.shot("volume");
    desk.drag(place, (0.0, -30.0));
    assert_eq!(by_hand(&mut desk), 3.0);
    assert!((loud(&desk.mix(), 1) - heard[1] - 3.0).abs() < 0.1);
    let place = sign(&mut desk);
    desk.click_at(place);
    desk.shot("volume-menu");
    desk.choose("Quieter");
    desk.choose("Quieter");
    assert_eq!(by_hand(&mut desk), 2.0);
    desk.key("escape");
    let mut desk = desk.reopen();
    assert_eq!(by_hand(&mut desk), 2.0, "kept with the mix");
    let place = sign(&mut desk);
    desk.click_at(place);
    desk.choose("As loud as the others");
    assert_eq!(by_hand(&mut desk), 0.0);
    desk.key("escape");
    desk.key("cmd-z");
    assert_eq!(by_hand(&mut desk), 2.0);
}

/// The key of a track is changed on its line: all of it, or from a break on
fn key_line() {
    let mut desk = Desk::with_set("key-line", 3);
    let mix = desk.mix();
    let key = mix.clips[1].track.key.clone();
    desk.click("KEY");
    let line = |desk: &mut Desk, share: f64| {
        let (x, top) = desk.in_clip(1, share, 0.0);
        let lane = desk.with(|p, _| (p.view.height - 56.0) / 2.0);
        (x, top + 20.0 + (lane - 20.0) / 2.0)
    };
    let step = desk.with(|p, _| ((p.view.height - 56.0) / 2.0 - 20.0) / 14.0);
    // All of it a semitone down
    let place = line(&mut desk, 0.3);
    desk.hover(place);
    desk.shot("key-line");
    desk.drag(place, (0.0, step));
    let lower = mix_planner::model::transposed(&key, -1);
    assert_eq!((desk.mix().clips[1].semitones, desk.mix().clips[1].last_key()), (-1, lower.clone()));
    assert_eq!(desk.mix().meeting_keys(2).0, lower, "the transition tells the new one");
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &mix));
    // From a place on: press there, then drag what is after it
    let place = line(&mut desk, 0.5);
    desk.click_at(place);
    assert_eq!(desk.mix().clips[1].turns.len(), 1);
    let after = line(&mut desk, 0.7);
    desk.drag(after, (0.0, -2.0 * step));
    let clip = desk.mix().clips[1].clone();
    assert_eq!((clip.semitones, clip.turns[0].semitones), (0, 2));
    assert_eq!((clip.key_at(clip.from + 5.0), clip.last_key()), (key, mix_planner::model::transposed(&clip.track.key, 2)));
    desk.hover((5.0, 5.0));
    desk.shot("key-turn");
    // The point itself, along
    let (x, y) = {
        let mix = desk.mix();
        let second = mix.to_mix(&mix.clips[1], clip.turns[0].at);
        (desk.on_timeline(second, 0.0).0, after.1 - 2.0 * step)
    };
    let bar = desk.with(|p, _| p.mix.bar() * p.view.scale);
    desk.drag((x, y), (8.0 * bar, 0.0));
    let moved = (desk.mix().clips[1].turns[0].at - clip.turns[0].at) / clip.track.bar();
    assert!((moved - 8.0).abs() < 1.1, "{moved} bars");
    let edited = desk.mix();
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &edited), "kept with the mix");
    // The beat stays where it was
    crate::playing::check_kicks(&edited, 15.0);
    let second = edited.to_mix(&edited.clips[1], edited.clips[1].turns[0].at);
    let x = desk.on_timeline(second, 0.0).0;
    desk.double_click_at((x, y));
    assert!(desk.mix().clips[1].turns.is_empty());
}

/// Beats that are off are set by pressing on a kick
fn beats() {
    let mut desk = Desk::with_set("beats", 3);
    let good = desk.mix().clips[1].track.clone();
    let beat = good.beat();
    let off = |desk: &mut Desk| (desk.mix().clips[1].track.grid.unwrap() - good.grid.unwrap() + beat / 2.0).rem_euclid(beat) - beat / 2.0;
    // Half a beat off, and the clip was cut by hand on those beats
    desk.with(|p, cx| {
        let mut wrong = good.clone();
        wrong.set_one(good.phrases[4] + beat / 2.0);
        p.mix.regrid(&wrong);
        let end = p.mix.clips[1].from + p.mix.clips[1].length() - 16.0 * 4.0 * beat;
        p.mix.trim(1, Edge::End, end, false);
        p.changed(cx);
    });
    assert!(off(&mut desk).abs() > 0.4 * beat);
    let wrong = desk.mix();
    let kick = wrong.to_mix(&wrong.clips[1], good.phrases[9]);
    // From afar the first press only comes nearer
    desk.key("b");
    let y = desk.in_clip(1, 0.5, 60.0).1;
    let x = desk.on_timeline(kick, 0.0).0;
    desk.hover((x, y));
    desk.shot("beats-far");
    desk.click_at((x, y));
    assert!(desk.with(|p, _| p.view.scale > 40.0 && p.looping.on));
    let x = desk.on_timeline(kick, 0.0).0 + 5.0;
    desk.hover((x, y));
    desk.shot("beats-near");
    desk.click_at((x, y));
    desk.until("set", |p| p.mix.clips[1].track.corrected && !p.looping.on && !p.message.contains("Setting"));
    let now = desk.mix();
    print!("{:.1} ms from the grid that was known", off(&mut desk) * 1000.0);
    assert!(off(&mut desk).abs() < 0.012);
    assert!(now.clips[1].track.phrases.iter().any(|p| (p - good.phrases[9]).abs() < 0.02), "a 32 begins there");
    let on_beat = |second: f64| ((second - now.clips[1].track.grid.unwrap()) / beat + 0.5).rem_euclid(1.0) - 0.5;
    assert!(on_beat(now.clips[1].to).abs() < 0.05, "the end that was cut by hand came along");
    assert!(now.off_by(1) % 4 == 0 || now.clips[1].overlap == 0.0);
    desk.shot("beats-set");
    desk.key("cmd-z");
    assert!(same(&desk.mix(), &wrong));
    desk.key("cmd-shift-z");
    let mut desk = desk.reopen();
    desk.until("analysed", |p| p.mix.clips.iter().all(|c| p.waves.contains_key(&c.track.file)));
    assert!(off(&mut desk).abs() < 0.012, "kept");
}
