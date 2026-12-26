//! Random edits and what they came to, recorded from the first version of the app: the mix has to go on doing the same.
use mix_planner::model::{relate, Edge, KeyRelation, Mix, Track, LEVELS};
use serde::Deserialize;

#[derive(Deserialize)]
struct Recorded {
    cases: Vec<Case>,
    relations: Vec<Vec<u8>>,
}
#[derive(Deserialize)]
struct Case {
    tracks: Vec<Track>,
    steps: Vec<Step>,
}
#[derive(Deserialize)]
struct Step {
    kind: String,
    j: usize,
    coarse: bool,
    a: f64,
    b: f64,
    result: f64,
    after: State,
}
#[derive(Deserialize)]
struct State {
    clips: Vec<Vec<f64>>,
    gains: Vec<Vec<f64>>,
    speeds: Vec<Vec<f64>>,
    points: Vec<Vec<f64>>,
}

fn recorded() -> Recorded {
    serde_json::from_str(include_str!("fixtures/edits.json")).unwrap()
}
fn state(mix: &Mix) -> State {
    let clips = mix.clips.iter().enumerate().map(|(j, c)| {
        let off = if j > 0 && c.overlap > 0.0 { mix.off_by(j) } else { 0 };
        let file = c.track.file[1..].parse().unwrap();
        vec![
            file,
            c.from,
            c.to,
            c.start,
            c.end,
            c.overlap,
            c.swap,
            off as f64,
            f64::from(u8::from(c.trimmed)),
            mix.to_clock(c.start),
            c.track.phrases().len() as f64,
        ]
    });
    let speeds = mix.clips.iter().map(|c| {
        let s = mix.speed_of(c);
        vec![s.time_of(c.from), s.time_of(c.to), s.place_at(100.0), mix.bpm_at(c.end)]
    });
    State {
        clips: clips.collect(),
        gains: [0.1, 0.37, 0.6, 0.93].iter().map(|p| (0..mix.clips.len()).flat_map(|j| mix.gains(j, p * mix.total())).collect()).collect(),
        speeds: speeds.collect(),
        points: mix.tempo_points().iter().map(|p| vec![p.second, p.point.bpm]).collect(),
    }
}
fn check(name: &str, place: &str, ours: &[Vec<f64>], theirs: &[Vec<f64>]) {
    let same = ours.len() == theirs.len() && ours.iter().flatten().zip(theirs.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-6);
    assert!(same, "{name} differ after {place}\nours   {ours:?}\ntheirs {theirs:?}");
}

#[test]
fn edits() {
    for (n, Case { tracks, steps }) in recorded().cases.into_iter().enumerate() {
        let mut mix = Mix::default();
        tracks.into_iter().for_each(|t| mix.add(t, mix.clips.len()));
        for (k, Step { kind, j, coarse, a, b, result, after }) in steps.into_iter().enumerate() {
            let edge = if a > 0.0 { Edge::End } else { Edge::Start };
            let point = mix.tempo_points().get(result.max(0.0) as usize).copied();
            let same = match kind.as_str() {
                "slide" => (mix.slide(j, a, coarse), true).1,
                "swap" => (mix.set_swap(j, a, coarse), true).1,
                "overlap" => (mix.set_overlap(j, a), true).1,
                "trim" => (mix.trim(j, edge, b, coarse), true).1,
                "cut" => mix.cut(edge, b).map_or(-1.0, |j| j as f64) == result,
                "shift" => {
                    let mut track = mix.clips[j].track.clone();
                    track.shift(a);
                    (mix.regrid(&track), true).1
                }
                "move" => mix.move_clip(j, a as isize) as f64 == result,
                "tempo" => {
                    mix.tempo = Some(a);
                    (mix.layout(), true).1
                }
                "addTempo" => (mix.add_tempo(a).map_or(-1.0, |p| p.second) - result).abs() < 1e-6,
                "setTempo" => (point.into_iter().for_each(|p| mix.set_tempo(p, a, b)), true).1,
                "removeTempo" => (point.into_iter().for_each(|p| mix.remove_tempo(p)), true).1,
                "level" => (mix.clips[j].levels[a as usize].set(LEVELS[b as usize], result), true).1,
                other => panic!("{other}?"),
            };
            let place = format!("mix {n}, step {k}: {kind} {j} {a} {b} {coarse}");
            assert!(same, "another answer from {place}");
            let ours = state(&mix);
            check("clips", &place, &ours.clips, &after.clips);
            check("gains", &place, &ours.gains, &after.gains);
            check("speeds", &place, &ours.speeds, &after.speeds);
            check("points", &place, &ours.points, &after.points);
        }
    }
}

#[test]
fn keys() {
    let number = |r: KeyRelation| match r {
        KeyRelation::Same => 0,
        KeyRelation::Neighbour => 1,
        KeyRelation::Boost => 2,
        KeyRelation::Lift => 3,
        KeyRelation::Mood => 4,
        KeyRelation::Drop => 5,
        KeyRelation::Clash => 9,
    };
    let keys: Vec<String> = std::iter::once(String::new()).chain(["m", "d"].iter().flat_map(|m| (1..=12).map(move |i| format!("{i}{m}")))).collect();
    for (a, row) in keys.iter().zip(recorded().relations) {
        assert_eq!(keys.iter().map(|b| number(relate(a, b))).collect::<Vec<_>>(), row, "from {a}");
    }
}
