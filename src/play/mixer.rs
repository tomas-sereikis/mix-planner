//! Lays the tracks of a score over each other. Runs inside the sound card's callback, so it never waits and never frees a track.
use super::eq::{Eq, BLOCK};
use super::limiter::{self, Limiter};
use super::score::{follow, Part};
use super::RATE;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A track at the speed it is played at, or a piece of it that was ready sooner
#[derive(Clone)]
pub struct Sound {
    /// Interleaved stereo
    pub data: Arc<Vec<f32>>,
    /// The frame of the track it begins at, and how many the whole track has
    pub first: i64,
    pub total: i64,
}
impl Sound {
    pub fn whole(data: Vec<f32>) -> Self {
        Self { first: 0, total: (data.len() / 2) as i64, data: Arc::new(data) }
    }
    /// From a frame on; nothing where it does not reach
    fn at(&self, frame: i64, out: &mut [f32]) {
        let (skip, from) = ((self.first - frame).max(0) as usize * 2, (frame - self.first).max(0) as usize * 2);
        out.fill(0.0);
        if let (Some(out), Some(data)) = (out.get_mut(skip..), self.data.get(from..)) {
            out.iter_mut().zip(data).for_each(|(y, x)| *y = *x);
        }
    }
}

/// Frames over which one sound goes over into another, 8 ms, and in which one begins or ends, 2 ms
const CROSS: usize = 352;
const EDGE: usize = 88;

fn frames(seconds: f64) -> i64 {
    (seconds * f64::from(RATE)).round() as i64
}

struct Deck {
    sound: Option<Sound>,
    /// The piece that was heard until the whole came, and how many frames of the change-over are left.
    /// It stays till the end: nothing may be freed here
    piece: Option<Sound>,
    left: usize,
    /// Added to the frame of the mix it gives the frame of the track
    offset: i64,
    start: i64,
    end: i64,
    eq: Eq,
}

impl Deck {
    fn new(part: &Part, sound: Option<Sound>) -> Self {
        let mut deck =
            Self { sound: None, piece: None, left: 0, offset: frames(part.from - part.at), start: frames(part.at), end: frames(part.end()), eq: Eq::default() };
        deck.fill(sound);
        deck
    }
    fn fill(&mut self, sound: Option<Sound>) {
        if let Some(sound) = sound {
            self.end = self.end.min(sound.total - self.offset);
            self.piece = self.sound.replace(sound);
            self.left = if self.piece.is_some() { CROSS } else { 0 };
        }
    }
    fn add(&mut self, part: &Part, from: i64, out: &mut [f32]) {
        let Some(sound) = &self.sound else { return };
        let (first, last) = (from.max(self.start), (from + (out.len() / 2) as i64).min(self.end));
        if first >= last {
            return;
        }
        let mut input = [0.0; BLOCK * 2];
        let input = &mut input[..(last - first) as usize * 2];
        sound.at(first + self.offset, input);
        if let Some(piece) = self.piece.as_ref().filter(|_| self.left > 0) {
            let mut old = [0.0; BLOCK * 2];
            piece.at(first + self.offset, &mut old[..input.len()]);
            for (y, x) in input.as_chunks_mut::<2>().0.iter_mut().zip(old.as_chunks::<2>().0) {
                let share = self.left as f32 / CROSS as f32;
                y[0] += (x[0] - y[0]) * share;
                y[1] += (x[1] - y[1]) * share;
                self.left = self.left.saturating_sub(1);
            }
        }
        let out = &mut out[(first - from) as usize * 2..][..input.len()];
        self.eq.add(input, part.knobs(first as f64 / f64::from(RATE)), out);
        // A track cut in the middle of a sound does not click
        for (i, y) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let left = self.end - first - i as i64;
            if left < EDGE as i64 {
                y.iter_mut().for_each(|v| *v *= left as f32 / EDGE as f32);
            }
        }
    }
}

/// A score being played
pub struct Program {
    id: u64,
    parts: Arc<Vec<Part>>,
    decks: Vec<Deck>,
    /// The next frame to be heard
    frame: i64,
    /// Frames heard so far, wherever they were
    played: i64,
}

impl Program {
    /// `sound`: those that are ready; the others can be filled in later
    pub fn new(id: u64, parts: Arc<Vec<Part>>, mut sound: impl FnMut(usize) -> Option<Sound>) -> Box<Self> {
        let decks = parts.iter().enumerate().map(|(i, p)| Deck::new(p, sound(i))).collect();
        Box::new(Self { id, parts, decks, frame: 0, played: 0 })
    }
    pub fn from(mut self: Box<Self>, second: f64) -> Box<Self> {
        self.frame = frames(second);
        self
    }
    pub fn fill(&mut self, i: usize, sound: Sound) {
        self.decks[i].fill(Some(sound));
    }
    /// Frees the tracks that are over: not while the sound card waits
    pub fn let_go(&mut self) {
        for deck in self.decks.iter_mut().filter(|d| d.end <= self.frame) {
            (deck.sound, deck.piece) = (None, None);
        }
    }
    pub fn seconds(&self) -> f64 {
        self.end() as f64 / f64::from(RATE)
    }
    fn end(&self) -> i64 {
        self.decks.iter().map(|d| d.end).max().unwrap_or(0)
    }
    /// Goes on where another one is, with the EQ as it is there
    fn take_over(&mut self, old: &Self) {
        let second = old.frame as f64 / f64::from(RATE);
        let (to, heard) = follow(&old.parts, second, &self.parts);
        let same = heard.filter(|&(i, j)| old.parts[i].is_same_sound(&self.parts[j]) && (to - self.parts[j].end()).abs() > 1e-9);
        self.frame = same.map_or(frames(to), |(i, j)| old.frame + old.decks[i].offset - self.decks[j].offset);
        self.played = old.played;
        for (part, deck) in self.parts.iter().zip(&mut self.decks) {
            let place = self.frame + deck.offset;
            let goes_on = |(p, d): &(&Part, &Deck)| p.is_same_sound(part) && (old.frame + d.offset - place).abs() <= 1;
            if let Some((_, before)) = old.parts.iter().zip(&old.decks).find(goes_on) {
                deck.eq = before.eq;
            }
        }
    }
    /// `out` is silent before
    pub fn render(&mut self, out: &mut [f32]) {
        for block in out.chunks_mut(BLOCK * 2) {
            for (part, deck) in self.parts.iter().zip(&mut self.decks) {
                deck.add(part, self.frame, block);
            }
            self.frame += (block.len() / 2) as i64;
            self.played += (block.len() / 2) as i64;
        }
    }
}

pub enum Order {
    Play(Box<Program>),
    /// The score was edited: what is heard goes on
    Change(Box<Program>),
    /// A track of a program that is now ready
    Fill(u64, usize, Sound),
    Stop,
}

/// What is heard, for whoever asks
#[derive(Clone, Copy)]
pub struct Heard {
    pub playing: bool,
    /// The program, also after it ended
    pub id: u64,
    second: f64,
    end: f64,
    when: Instant,
}
impl Heard {
    pub fn second(&self) -> f64 {
        // Without a sound card nothing goes on
        let since = if self.playing { self.when.elapsed().as_secs_f64().min(0.5) } else { 0.0 };
        (self.second + since).min(self.end)
    }
    pub fn end(&self) -> f64 {
        self.end
    }
}

pub struct Mixer {
    orders: Receiver<Order>,
    /// Programs no longer needed, to be freed elsewhere
    done: Sender<Box<Program>>,
    heard: Arc<Mutex<Heard>>,
    now: Option<Box<Program>>,
    before: Option<Box<Program>>,
    /// Frames of the change-over that are left, and how many there were
    left: usize,
    of: usize,
    /// Where `before` is mixed
    aside: Vec<f32>,
    limiter: Limiter,
}

impl Mixer {
    pub fn new(orders: Receiver<Order>, done: Sender<Box<Program>>) -> (Self, Arc<Mutex<Heard>>) {
        let heard = Arc::new(Mutex::new(Heard { playing: false, id: 0, second: 0.0, end: 0.0, when: Instant::now() }));
        let mixer = Self {
            orders,
            done,
            heard: heard.clone(),
            now: None,
            before: None,
            left: 0,
            of: 1,
            aside: Vec::with_capacity(1 << 16),
            limiter: Limiter::default(),
        };
        (mixer, heard)
    }

    /// The next piece, interleaved stereo. `late`: how long it takes until it is heard
    pub fn render(&mut self, out: &mut [f32], late: Duration) {
        while let Ok(order) = self.orders.try_recv() {
            self.obey(order);
        }
        out.fill(0.0);
        if let Some(program) = &mut self.now {
            program.render(out);
        }
        if self.left > 0 {
            self.cross(out);
        }
        self.limiter.run(out);
        self.tell(late);
    }
    fn obey(&mut self, order: Order) {
        let next = match order {
            Order::Fill(id, i, sound) => {
                if let Some(deck) = self.now.as_mut().filter(|p| p.id == id).and_then(|p| p.decks.get_mut(i)) {
                    deck.fill(Some(sound));
                }
                return;
            }
            Order::Play(program) => Some(program),
            Order::Change(mut program) => {
                // It has ended meanwhile
                let Some(old) = &self.now else { return self.free(Some(program)) };
                program.take_over(old);
                Some(program)
            }
            Order::Stop => None,
        };
        let old = std::mem::replace(&mut self.now, next);
        self.of = if old.is_some() && self.now.is_some() { CROSS } else { EDGE };
        self.left = self.of;
        let older = std::mem::replace(&mut self.before, old);
        self.free(older);
    }
    fn cross(&mut self, out: &mut [f32]) {
        self.aside.clear();
        self.aside.resize(out.len(), 0.0);
        if let Some(program) = &mut self.before {
            program.render(&mut self.aside);
        }
        for (y, x) in out.as_chunks_mut::<2>().0.iter_mut().zip(self.aside.as_chunks::<2>().0) {
            let share = self.left as f32 / self.of as f32;
            y[0] += (x[0] - y[0]) * share;
            y[1] += (x[1] - y[1]) * share;
            self.left = self.left.saturating_sub(1);
        }
        if self.left == 0 {
            let old = self.before.take();
            self.free(old);
        }
    }
    fn tell(&mut self, late: Duration) {
        // Whoever reads it holds it for a moment only; then the next piece tells it
        if let Ok(mut heard) = self.heard.try_lock() {
            if let Some(program) = &self.now {
                let late = (late.as_secs_f64() * f64::from(RATE)) as i64 + limiter::AHEAD as i64;
                let playing = program.frame < program.end();
                *heard = Heard {
                    playing,
                    id: program.id,
                    second: if playing { (program.frame - late.min(program.played)) as f64 / f64::from(RATE) } else { program.seconds() },
                    end: program.seconds(),
                    when: Instant::now(),
                };
            } else {
                heard.playing = false;
            }
        }
        if self.now.as_ref().is_some_and(|p| p.frame >= p.end()) {
            let old = self.now.take();
            self.free(old);
        }
    }
    fn free(&self, program: Option<Box<Program>>) {
        if let Some(program) = program {
            let _ = self.done.send(program);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    const SECOND: usize = RATE as usize;

    fn part(file: &str, at: f64, from: f64, to: f64) -> Part {
        Part {
            file: file.into(),
            repeats: Default::default(),
            tempos: Default::default(),
            speed: crate::music::speed::SpeedCurve::constant(1.0),
            at,
            from,
            to: Some(to),
            fades: vec![],
            gain: 1.0,
            pitch: Default::default(),
        }
    }
    /// A sound that says where it is: rising through a track of ten seconds
    fn ramp() -> Sound {
        Sound::whole((0..SECOND * 10).flat_map(|i| [i as f32 / (SECOND * 10) as f32 * 0.9; 2]).collect())
    }
    fn program(id: u64, parts: Vec<Part>) -> Box<Program> {
        Program::new(id, Arc::new(parts), |_| Some(ramp()))
    }
    struct Rig {
        mixer: Mixer,
        heard: Arc<Mutex<Heard>>,
        orders: Sender<Order>,
    }
    fn rig() -> Rig {
        let ((orders, inbox), (done, _)) = (channel(), channel());
        let (mixer, heard) = Mixer::new(inbox, done);
        Rig { mixer, heard, orders }
    }
    impl Rig {
        fn hear(&mut self, frames: usize) -> Vec<f32> {
            let mut out = vec![0.0; frames * 2];
            out.chunks_mut(1024).for_each(|c| self.mixer.render(c, Duration::ZERO));
            out.iter().step_by(2).copied().collect()
        }
        fn playing(&self) -> bool {
            self.heard.lock().unwrap().playing
        }
    }
    /// Seconds of the track that a value of the ramp stands for
    fn place(value: f32) -> f64 {
        f64::from(value) / 0.9 * 10.0
    }
    fn smooth(sound: &[f32]) -> bool {
        sound.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01)
    }

    #[test]
    fn starts_on_its_place_and_ends_by_itself() {
        let mut r = rig();
        r.orders.send(Order::Play(program(1, vec![part("a", 1.0, 2.0, 4.0)]).from(0.5))).unwrap();
        let out = r.hear(SECOND * 2);
        let start = SECOND / 2 + limiter::AHEAD;
        assert!(out[..start].iter().all(|v| *v == 0.0));
        assert!((place(out[start]) - 2.0).abs() < 1e-3 && (place(out[start + SECOND]) - 3.0).abs() < 1e-3);
        assert!(r.playing());
        r.hear(SECOND);
        assert!(!r.playing());
        assert_eq!(r.heard.lock().unwrap().second(), 3.0);
        assert!(r.hear(1000).iter().all(|v| *v == 0.0));
    }
    #[test]
    fn an_edit_is_not_heard_on_the_track_that_goes_on() {
        let mut r = rig();
        r.orders.send(Order::Play(program(1, vec![part("a", 0.0, 0.0, 10.0)]))).unwrap();
        r.hear(SECOND + 77);
        // Cut a second off its start and moved three later
        r.orders.send(Order::Change(program(2, vec![part("a", 3.0, 1.0, 9.0)]))).unwrap();
        let out = r.hear(SECOND);
        assert!((place(out[999]) - (SECOND + 77 + 999 - limiter::AHEAD) as f64 / SECOND as f64).abs() < 1e-3);
        assert!(out.windows(2).all(|w| (w[1] - w[0] - 0.9 / (SECOND * 10) as f32).abs() < 1e-5), "not a frame missing");
        let heard = r.heard.lock().unwrap();
        assert!((heard.second() - 4.0).abs() < 0.02 && heard.id == 2);
    }
    #[test]
    fn jumps_and_stops_do_not_click() {
        let mut r = rig();
        r.orders.send(Order::Play(program(1, vec![part("a", 0.0, 0.0, 10.0)]).from(5.0))).unwrap();
        let mut out = r.hear(5000);
        r.orders.send(Order::Play(program(2, vec![part("a", 0.0, 0.0, 10.0)]).from(9.0))).unwrap();
        out.extend(r.hear(5000));
        r.orders.send(Order::Change(program(3, vec![part("b", 0.0, 0.0, 10.0)]))).unwrap();
        out.extend(r.hear(5000));
        r.orders.send(Order::Stop).unwrap();
        out.extend(r.hear(5000));
        assert!(smooth(&out));
        assert!(!r.playing() && out[out.len() - 1] == 0.0);
    }
    #[test]
    fn a_track_that_was_not_ready_joins_in_its_place() {
        let mut r = rig();
        let parts = Arc::new(vec![part("a", 0.0, 0.0, 3.0), part("b", 1.0, 0.0, 5.0)]);
        let mut only_first = Program::new(7, parts, |i| (i == 0).then(ramp));
        only_first.decks[0].sound = Some(Sound::whole(vec![0.0; SECOND * 20]));
        r.orders.send(Order::Play(only_first)).unwrap();
        assert!(r.hear(SECOND * 2).iter().all(|v| *v == 0.0));
        r.orders.send(Order::Fill(6, 1, ramp())).unwrap();
        r.orders.send(Order::Fill(7, 1, ramp())).unwrap();
        let out = r.hear(SECOND);
        assert!((place(out[5000]) - 1.0 - (5000 - limiter::AHEAD) as f64 / SECOND as f64).abs() < 1e-3);
    }
    #[test]
    fn the_whole_track_takes_over_from_a_piece_unheard() {
        let mut r = rig();
        let Sound { data, total, .. } = ramp();
        let piece = Sound { data: Arc::new(data[SECOND * 2 * 4..SECOND * 2 * 6].to_vec()), first: SECOND as i64 * 4, total };
        let program = Program::new(1, Arc::new(vec![part("a", 0.0, 0.0, 10.0)]), |_| Some(piece.clone()));
        assert_eq!(program.seconds(), 10.0);
        r.orders.send(Order::Play(program.from(4.5))).unwrap();
        let mut out = r.hear(SECOND);
        r.orders.send(Order::Fill(1, 0, ramp())).unwrap();
        out.extend(r.hear(SECOND * 2));
        assert!((place(out[SECOND * 3 - 1]) - 7.5).abs() < 0.01);
        assert!(out[limiter::AHEAD + EDGE..].windows(2).all(|w| (w[1] - w[0] - 0.9 / (SECOND * 10) as f32).abs() < 1e-5), "not a frame missing");
    }
    #[test]
    fn the_fades_of_the_score_are_heard() {
        let mut r = rig();
        let mut p = part("a", 0.0, 0.0, 10.0);
        p.fades = vec![[0.0, 1.0, 1.0, 1.0, 1.0], [5.0, 1.0, 1.0, 1.0, 1.0], [7.0, 1.0, 1.0, 1.0, 0.0]];
        r.orders.send(Order::Play(program(1, vec![p]).from(5.0))).unwrap();
        let out = r.hear(SECOND * 2);
        assert!((place(out[SECOND + limiter::AHEAD]) - 3.0).abs() < 0.02, "half of what is there at 6 s");
        assert!(out[out.len() - 1].abs() < 0.01);
    }
}
