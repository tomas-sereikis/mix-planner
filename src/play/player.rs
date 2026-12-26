//! Plays a score: loads what is needed, keeps loading ahead of the playhead, and lets edits in without a break.
use super::mixer::{Order, Program};
use super::output::{Kind, Output};
use super::prepared::Prepared;
use super::score::{follow, Part};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// Seconds ahead of the playhead at which a track is loaded, and how often that is looked at
const AHEAD: f64 = 45.0;
const LOOK_EVERY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy)]
pub enum Start {
    /// Of the mix
    Second(f64),
    /// 0..1 of one track that is listened to aside; what was made ready for the mix stays ready
    Share(f64),
}

#[derive(Debug)]
pub struct Request {
    /// Requests may overtake each other: one with a lower number than another that was already seen is ignored
    pub turn: u64,
    pub parts: Vec<Part>,
}

#[derive(Debug)]
pub struct Status {
    /// The request that is being heard
    pub turn: u64,
    pub playing: bool,
    /// What is heard now, and the end
    pub second: f64,
    pub total: f64,
    /// Tracks in the memory
    pub held: usize,
    /// Why a track further on could not be loaded; told once
    pub error: Option<String>,
}

#[derive(Default)]
struct State {
    /// The newest request
    turn: u64,
    /// What the mixer has got
    playing: Option<Playing>,
    /// Made ready for the mix
    warm: Arc<Vec<Part>>,
    /// Being made ready for the newest request: not to be thrown out before the mixer gets it
    coming: Vec<Part>,
    error: Option<String>,
}
struct Playing {
    id: u64,
    parts: Arc<Vec<Part>>,
    /// Those the mixer has the sound of, or that cannot be loaded
    settled: Vec<bool>,
}

struct Inside {
    state: Mutex<State>,
    changed: Condvar,
    prepared: Prepared,
    output: Output,
}
pub struct Player(Arc<Inside>);

fn at(parts: &[Part], second: f64) -> Vec<&Part> {
    parts.iter().filter(|p| p.at <= second + 0.5 && p.end() > second).collect()
}

impl Player {
    pub fn new(kind: Kind) -> Self {
        let inside = Arc::new(Inside { state: Default::default(), changed: Condvar::new(), prepared: Default::default(), output: Output::new(kind) });
        let ahead = inside.clone();
        std::thread::spawn(move || ahead.load_ahead());
        Self(inside)
    }

    /// Answers when it sounds, or when something newer took its place
    pub fn play(&self, Request { turn, parts }: Request, start: Start) -> Result<Status, String> {
        let me = &self.0;
        if !me.take(turn) {
            return Ok(me.status());
        }
        // Where a share of the whole lies is known once it is loaded
        let second = if let Start::Second(s) = start { s } else { 0.0 };
        let needed = at(&parts, second);
        if needed.iter().any(|p| me.prepared.ready(p).is_none()) {
            me.silence(turn);
        }
        if let Err(e) = me.get_ready(turn, &needed) {
            me.silence(turn);
            return Err(e);
        }
        me.output.open()?;
        if matches!(start, Start::Second(_)) {
            me.state.lock().unwrap().warm = Default::default();
        }
        me.hand_over(turn, parts, |program| {
            let from = if let Start::Share(s) = start { s.clamp(0.0, 1.0) * program.seconds() } else { second };
            Order::Play(program.from(from))
        });
        Ok(me.status())
    }

    /// The score was edited. What is heard goes on, and the old sound stays until the new one is ready
    pub fn change(&self, Request { turn, parts }: Request) -> Result<Status, String> {
        let me = &self.0;
        let old = {
            let state = me.state.lock().unwrap();
            state.playing.as_ref().map(|p| p.parts.clone())
        };
        let (Some(old), true) = (old, me.take(turn)) else { return Ok(me.status()) };
        let (second, _) = follow(&old, me.output.heard().second(), &parts);
        me.get_ready(turn, &at(&parts, second))?;
        me.hand_over(turn, parts, Order::Change);
        Ok(me.status())
    }

    pub fn stop(&self, turn: u64) {
        if self.0.take(turn) {
            self.0.silence(turn);
        }
    }

    /// Keeping the key takes seconds a track, so what is likely to be played next is made ready beforehand
    pub fn warm(&self, parts: Vec<Part>) {
        let me = &self.0;
        let mut state = me.state.lock().unwrap();
        // The mix that is playing loads its own
        if state.playing.is_some() && state.warm.is_empty() {
            return;
        }
        state.warm = Arc::new(parts);
        let heard = state.playing.iter().flat_map(|p| p.parts.iter());
        me.prepared.keep_only(heard.chain(state.warm.iter()).chain(&state.coming));
        for part in state.warm.iter() {
            let (me, part) = (me.clone(), part.clone());
            // An error is told when the track is really played
            std::thread::spawn(move || me.prepared.get(&part).map(drop));
        }
    }

    pub fn status(&self) -> Status {
        self.0.status()
    }

    /// The first part alone, all of it, as the mixer makes it: for measuring
    pub fn render(parts: Vec<Part>) -> Result<Vec<f32>, String> {
        let prepared = Prepared::default();
        prepared.get_all(&parts.iter().collect::<Vec<_>>())?;
        let parts = Arc::new(parts);
        let mut program = Program::new(0, parts.clone(), |i| prepared.ready(&parts[i]));
        let mut out = vec![0.0; (program.seconds() * f64::from(super::RATE)) as usize * 2];
        program.render(&mut out);
        Ok(out)
    }
}

impl Inside {
    /// Whether this is the newest request
    fn take(&self, turn: u64) -> bool {
        let mut state = self.state.lock().unwrap();
        let newest = turn > state.turn;
        state.turn = state.turn.max(turn);
        newest
    }
    fn silence(&self, turn: u64) {
        let mut state = self.state.lock().unwrap();
        if state.turn == turn && state.playing.take().is_some() {
            self.output.send(Order::Stop);
        }
    }
    fn get_ready(&self, turn: u64, parts: &[&Part]) -> Result<(), String> {
        let mut state = self.state.lock().unwrap();
        if state.turn == turn {
            state.coming = parts.iter().map(|p| (*p).clone()).collect();
        }
        drop(state);
        self.prepared.get_all(parts)
    }
    fn hand_over(&self, turn: u64, parts: Vec<Part>, order: impl FnOnce(Box<Program>) -> Order) {
        let mut state = self.state.lock().unwrap();
        if state.turn != turn {
            return;
        }
        let parts = Arc::new(parts);
        let mut settled = vec![];
        let program = Program::new(turn, parts.clone(), |i| {
            let sound = self.prepared.ready(&parts[i]);
            settled.push(sound.is_some());
            sound
        });
        state.playing = Some(Playing { id: turn, parts, settled });
        state.error = None;
        state.coming.clear();
        self.output.send(order(program));
        drop(state);
        let began = Instant::now();
        while self.output.heard().id < turn && began.elapsed() < Duration::from_millis(300) {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.changed.notify_all();
    }

    fn status(&self) -> Status {
        let mut state = self.state.lock().unwrap();
        let heard = self.output.heard();
        // What was handed over last may not be heard yet
        let playing = state.playing.as_ref().is_some_and(|p| heard.playing || heard.id < p.id);
        Status { turn: heard.id, playing, second: heard.second(), total: heard.end(), held: self.prepared.held(), error: state.error.take() }
    }

    fn load_ahead(&self) {
        let mut state = self.state.lock().unwrap();
        loop {
            let Some(playing) = &state.playing else {
                state = self.changed.wait(state).unwrap();
                continue;
            };
            let heard = self.output.heard();
            if heard.id == playing.id && !heard.playing {
                state.playing = None;
                continue;
            }
            let (id, parts, now) = (playing.id, playing.parts.clone(), heard.second());
            let near = |p: &Part| p.end() >= now && p.at <= now + AHEAD;
            if heard.id == id {
                self.prepared.keep_only(parts.iter().filter(|p| near(p)).chain(state.warm.iter()).chain(&state.coming));
                if let Some(i) = (0..parts.len()).find(|i| !playing.settled[*i] && near(&parts[*i])) {
                    drop(state);
                    let sound = self.prepared.get(&parts[i]);
                    state = self.state.lock().unwrap();
                    if let Some(playing) = state.playing.as_mut().filter(|p| p.id == id) {
                        playing.settled[i] = true;
                        match sound {
                            Ok(sound) => self.output.send(Order::Fill(id, i, sound)),
                            Err(e) => state.error = Some(e),
                        }
                    }
                    continue;
                }
            }
            state = self.changed.wait_timeout(state, LOOK_EVERY).unwrap().0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::audio::Pcm;
    use crate::music::speed::SpeedCurve;
    use std::path::PathBuf;

    /// Tracks of 20 seconds of quiet noise in a folder of their own
    struct Tracks(PathBuf);
    impl Drop for Tracks {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    impl Tracks {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("mix-planner-play-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            for t in ["a", "b"] {
                let data = (0..44_100 * 40).map(|i: i32| (i.wrapping_mul(7919) % 1000) as f32 / 10_000.0).collect();
                std::fs::write(dir.join(t), Pcm { rate: 44_100, data }.wav()).unwrap();
            }
            Self(dir)
        }
        fn part(&self, name: &str, speed: f64, at: f64, to: f64) -> Part {
            Part { file: self.0.join(name).to_string_lossy().into(), speed: SpeedCurve::constant(speed), at, from: 0.0, to: Some(to), fades: vec![] }
        }
    }
    fn request(turn: u64, parts: Vec<Part>) -> Request {
        Request { turn, parts }
    }
    fn wait(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    #[test]
    fn plays_on_through_edits_and_ends() {
        let t = Tracks::new("edits");
        let p = Player::new(Kind::Pretend);
        let s = p.play(request(1, vec![t.part("a", 1.0, 0.0, 20.0)]), Start::Second(10.0)).unwrap();
        assert!(s.playing && s.turn == 1 && (s.second - 10.0).abs() < 0.05, "{s:?}");
        wait(300);
        // Another tempo and a track before it
        let s = p.change(request(2, vec![t.part("b", 1.0, 0.0, 20.0), t.part("a", 1.25, 20.0, 16.0)])).unwrap();
        assert!(s.playing && s.turn == 2);
        let place = (s.second - 20.0) * 1.25;
        assert!((10.3..11.5).contains(&place), "{place}");
        let s = p.play(request(3, vec![t.part("a", 1.0, 0.0, 20.0)]), Start::Second(19.7)).unwrap();
        assert!((s.total - 20.0).abs() < 1e-3);
        wait(700);
        let s = p.status();
        assert!(!s.playing && s.second == s.total, "{s:?}");
        // It can be started again after its sound card had its rest
        wait(1500);
        assert!(p.play(request(4, vec![t.part("a", 1.0, 0.0, 20.0)]), Start::Share(0.5)).unwrap().playing);
        wait(200);
        assert!((p.status().second - 10.2).abs() < 0.1);
        p.stop(5);
        assert!(!p.status().playing);
    }
    /// Getting a long track ready takes longer than it takes until the memory is tidied up
    #[test]
    fn a_track_at_another_tempo_sounds_at_once_when_it_is_ready() {
        let t = Tracks::new("tempo");
        let data = (0..44_100 * 2 * 400).map(|i: i32| (i.wrapping_mul(7919) % 1000) as f32 / 10_000.0).collect();
        std::fs::write(t.0.join("long"), Pcm { rate: 44_100, data }.wav()).unwrap();
        let p = Player::new(Kind::Pretend);
        p.play(request(1, vec![t.part("long", 1.0, 0.0, 400.0)]), Start::Second(10.0)).unwrap();
        let began = Instant::now();
        let s = p.change(request(2, vec![t.part("long", 1.05, 0.0, 380.0)])).unwrap();
        assert!(began.elapsed() > LOOK_EVERY, "it has to be long for this: {:?}", began.elapsed());
        assert!(s.playing && s.turn == 2);
        assert_eq!(p.0.state.lock().unwrap().playing.as_ref().unwrap().settled, [true], "it has its sound");
    }
    #[test]
    fn an_older_request_changes_nothing() {
        let t = Tracks::new("older");
        let p = Player::new(Kind::Pretend);
        p.stop(9);
        assert!(!p.play(request(8, vec![t.part("a", 1.0, 0.0, 20.0)]), Start::Second(0.0)).unwrap().playing);
        // Stopped while it is being loaded
        std::thread::scope(|s| {
            let loading = s.spawn(|| p.play(request(10, vec![t.part("a", 1.1, 0.0, 18.0)]), Start::Second(0.0)).unwrap());
            p.stop(11);
            loading.join().unwrap();
        });
        assert!(!p.status().playing);
    }
    #[test]
    fn what_comes_next_is_loaded_ahead_and_the_rest_leaves_the_memory() {
        let t = Tracks::new("ahead");
        let p = Player::new(Kind::Pretend);
        let far = t.part("b", 1.0, 100.0, 20.0);
        p.warm(vec![far.clone(), t.part("a", 1.0, 0.0, 20.0)]);
        wait(300);
        assert_eq!(p.status().held, 2);
        let gone = Part { file: "/nowhere.wav".into(), ..t.part("a", 1.0, 15.0, 10.0) };
        p.play(request(1, vec![t.part("a", 1.0, 0.0, 20.0), gone.clone(), far]), Start::Second(1.0)).unwrap();
        wait(300);
        let s = p.status();
        assert!(s.playing && s.held == 1, "{s:?}");
        assert!(s.error.unwrap().contains("nowhere") && p.status().error.is_none(), "told once");
        assert!(p.play(request(2, vec![gone]), Start::Second(15.0)).is_err());
        assert!(!p.status().playing);
    }
}
