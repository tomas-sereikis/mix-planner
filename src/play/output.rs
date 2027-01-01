//! The sound card. It is open only while something is played, so the Mac can sleep, and it is opened anew when it stalls.
use super::mixer::{Heard, Mixer, Order, Program};
use super::resample::Stream as Converter;
use super::RATE;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::ErrorKind;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// What is chosen in macOS, also when that changes
    Speakers,
    /// No sound card at all, only its pace: for tests
    Pretend,
}

/// How long it stays open after the last sound
const REST_AFTER: Duration = Duration::from_secs(1);
/// Without a call for so long it is stuck
const STALLED: Duration = Duration::from_millis(1500);
const LOOK_EVERY: Duration = Duration::from_millis(250);

type Shared = Arc<Mutex<Mixer>>;
type Answer = Sender<Result<(), String>>;

pub struct Output {
    orders: Sender<Order>,
    done: Mutex<Receiver<Box<Program>>>,
    heard: Arc<Mutex<Heard>>,
    wake: Sender<Answer>,
}

impl Output {
    pub fn new(kind: Kind) -> Self {
        let ((orders, inbox), (done, retired), (wake, calls)) = (channel(), channel(), channel());
        let (mixer, heard) = Mixer::new(inbox, done);
        let card = Card { kind, mixer: Arc::new(Mutex::new(mixer)), heard: heard.clone(), calls: Default::default(), lost: Default::default() };
        std::thread::spawn(move || card.keep(&calls));
        Self { orders, done: Mutex::new(retired), heard, wake }
    }
    pub fn heard(&self) -> Heard {
        *self.heard.lock().unwrap()
    }
    /// Opens the sound card if it rests
    pub fn open(&self) -> Result<(), String> {
        let (answer, opened) = channel();
        let gone = |_| "The sound card is not reachable".to_string();
        self.wake.send(answer).map_err(|_| gone(()))?;
        opened.recv().map_err(|_| gone(()))?
    }
    pub fn send(&self, order: Order) {
        while self.done.lock().unwrap().try_recv().is_ok() {}
        let _ = self.orders.send(order);
    }
}

struct Card {
    kind: Kind,
    mixer: Shared,
    heard: Arc<Mutex<Heard>>,
    /// Pieces asked for so far
    calls: Arc<AtomicU64>,
    /// The sound card went away
    lost: Arc<AtomicBool>,
}

/// Dropping either closes it
enum Open {
    Card(#[allow(dead_code)] cpal::Stream),
    Pretend(Arc<AtomicBool>),
}
impl Drop for Open {
    fn drop(&mut self) {
        if let Self::Pretend(running) = self {
            running.store(false, Ordering::Relaxed);
        }
    }
}

impl Card {
    fn keep(self, wake: &Receiver<Answer>) {
        let mut open: Option<Open> = None;
        let mut used = Instant::now();
        let mut called = (0, Instant::now());
        loop {
            let asleep = open.is_none() && !self.is_playing();
            match wake.recv_timeout(if asleep { Duration::MAX } else { LOOK_EVERY }) {
                Ok(answer) => {
                    used = Instant::now();
                    let result = if open.is_some() { Ok(()) } else { self.open().map(|o| open = Some(o)) };
                    called.1 = used;
                    let _ = answer.send(result);
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let now = Instant::now();
            let calls = self.calls.load(Ordering::Relaxed);
            if calls != called.0 {
                called = (calls, now);
            }
            if !self.is_playing() {
                if now - used > REST_AFTER {
                    open = None;
                }
                continue;
            }
            used = now;
            if self.lost.swap(false, Ordering::Relaxed) || open.is_none() || now - called.1 > STALLED {
                // The old one is closed first. If none can be opened now, it is tried again at the next look
                drop(open.take());
                open = self.open().ok();
                called.1 = now;
            }
        }
    }
    fn is_playing(&self) -> bool {
        self.heard.lock().unwrap().playing
    }

    fn open(&self) -> Result<Open, String> {
        self.lost.store(false, Ordering::Relaxed);
        if self.kind == Kind::Pretend {
            return Ok(self.pretend());
        }
        let device = cpal::default_host().default_output_device().ok_or("There is no sound card")?;
        let config = device.default_output_config().map_err(|e| format!("The sound card does not answer: {e}"))?;
        let (channels, rate) = (usize::from(config.channels()), config.sample_rate());
        let (mixer, calls, lost) = (self.mixer.clone(), self.calls.clone(), self.lost.clone());
        let mut converter = (rate != RATE).then(|| Converter::new(RATE, rate));
        let mut stereo: Vec<f32> = Vec::with_capacity(1 << 16);
        let play = move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
            calls.fetch_add(1, Ordering::Relaxed);
            // Taken by nobody else once an older stream is closed
            let Ok(mut mixer) = mixer.try_lock() else { return out.fill(0.0) };
            let time = info.timestamp();
            let late = time.playback.duration_since(time.callback);
            stereo.clear();
            stereo.resize(out.len() / channels * 2, 0.0);
            match &mut converter {
                Some(c) => c.fill(&mut stereo, |x| mixer.render(x, late)),
                None => mixer.render(&mut stereo, late),
            }
            for (frame, s) in out.chunks_mut(channels).zip(stereo.as_chunks::<2>().0) {
                frame.fill(0.0);
                match frame {
                    [one] => *one = (s[0] + s[1]) / 2.0,
                    [left, right, ..] => (*left, *right) = (s[0], s[1]),
                    [] => {}
                }
            }
        };
        let failed = move |e: cpal::Error| {
            // It goes over to another sound card by itself, and a late piece is only a late piece
            if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::DeviceChanged) {
                lost.store(true, Ordering::Relaxed);
            }
        };
        let stream = device.build_output_stream(config.config(), play, failed, None).map_err(|e| format!("The sound card cannot be used: {e}"))?;
        stream.play().map_err(|e| format!("The sound card does not start: {e}"))?;
        Ok(Open::Card(stream))
    }

    fn pretend(&self) -> Open {
        let running = Arc::new(AtomicBool::new(true));
        let (on, mixer, calls) = (running.clone(), self.mixer.clone(), self.calls.clone());
        std::thread::spawn(move || {
            let (began, mut made) = (Instant::now(), 0);
            let mut piece = [0.0; 512];
            while on.load(Ordering::Relaxed) {
                while made < (began.elapsed().as_secs_f64() * f64::from(RATE)) as usize {
                    mixer.lock().unwrap().render(&mut piece, Duration::ZERO);
                    calls.fetch_add(1, Ordering::Relaxed);
                    made += piece.len() / 2;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        Open::Pretend(running)
    }
}

#[cfg(test)]
mod tests {
    use super::super::mixer::Program;
    use super::super::score::Part;
    use super::*;

    #[test]
    fn a_sound_card_that_goes_away_is_opened_again_and_the_music_goes_on() {
        let ((orders, inbox), (done, _retired), (wake, calls)) = (channel(), channel(), channel());
        let (mixer, heard) = Mixer::new(inbox, done);
        let lost = Arc::new(AtomicBool::new(false));
        let card = Card { kind: Kind::Pretend, mixer: Arc::new(Mutex::new(mixer)), heard: heard.clone(), calls: Default::default(), lost: lost.clone() };
        let asked = card.calls.clone();
        std::thread::spawn(move || card.keep(&calls));
        let (answer, opened) = channel();
        wake.send(answer).unwrap();
        opened.recv().unwrap().unwrap();
        let part = Part {
            file: "a".into(),
            repeats: Default::default(),
            tempos: Default::default(),
            speed: crate::music::speed::SpeedCurve::constant(1.0),
            at: 0.0,
            from: 0.0,
            to: None,
            fades: vec![],
            gain: 1.0,
            pitch: Default::default(),
        };
        orders.send(Order::Play(Program::new(1, Arc::new(vec![part]), |_| Some(super::super::mixer::Sound::whole(vec![0.0; RATE as usize * 20]))))).unwrap();
        let pause = |ms| std::thread::sleep(Duration::from_millis(ms));
        pause(100);
        lost.store(true, Ordering::Relaxed);
        pause(600);
        assert!(!lost.load(Ordering::Relaxed), "noticed");
        let before = asked.load(Ordering::Relaxed);
        pause(200);
        assert!(asked.load(Ordering::Relaxed) > before && heard.lock().unwrap().second() > 0.7);
        orders.send(Order::Stop).unwrap();
        pause(1600);
        let before = asked.load(Ordering::Relaxed);
        pause(100);
        assert_eq!(asked.load(Ordering::Relaxed), before, "it rests");
    }
}
