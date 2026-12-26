use super::Planner;
use crate::backend::SoundReply;
use crate::score::Score;
use gpui::{AppContext, Context, Task};
use serde_json::{json, Value};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Between two looks at what is really heard
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// Seconds by which the shown place may be off: correcting less would only make it tremble
const TOLERANCE: f64 = 0.008;
/// Between two changes of the sound while something is dragged
pub const REDRAW_EVERY: Duration = Duration::from_millis(30);

pub enum Sound {
    Silent,
    Loading { from: f64 },
    Playing(Score),
}

pub struct Playing {
    pub state: Sound,
    /// The player ignores a request that was overtaken by a newer one
    turn: u64,
    /// The second heard at a moment
    heard: (f64, Instant),
    total: f64,
    looking: Option<Task<()>>,
    redrawing: Option<Task<()>>,
    warming: Option<Task<()>>,
}
impl Default for Playing {
    fn default() -> Self {
        let turn = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        Self { state: Sound::Silent, turn, heard: (0.0, Instant::now()), total: 0.0, looking: None, redrawing: None, warming: None }
    }
}
impl Playing {
    pub fn is_active(&self) -> bool {
        !matches!(self.state, Sound::Silent)
    }
    pub fn is_playing(&self) -> bool {
        matches!(self.state, Sound::Playing(_))
    }
    /// Second of the score being heard
    fn second(&self) -> f64 {
        (self.heard.0 + self.heard.1.elapsed().as_secs_f64()).min(self.total)
    }
}

impl Planner {
    /// Moves the playhead to what is heard
    pub fn follow_sound(&mut self) {
        if let Sound::Playing(score) = &self.sound.state {
            self.head = score.second_at(&self.mix, self.sound.second());
        }
    }
    pub fn start(&mut self, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return;
        }
        self.view.away = false;
        self.play_from(self.head, cx);
    }
    fn play_from(&mut self, from: f64, cx: &mut Context<Self>) {
        let score = Score::new(&self.mix);
        self.sound.state = Sound::Loading { from };
        let request = json!({"parts": score.parts(), "start": {"second": self.mix.to_clock(from)}});
        self.ask("/sound/play", request, Some(score), cx);
        cx.notify();
    }
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.sound.is_active() {
            self.sound.state = Sound::Silent;
            self.ask("/sound/stop", json!({}), None, cx);
            self.warm(cx);
            cx.notify();
        }
    }
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.sound.is_active() {
            return self.stop(cx);
        }
        if self.head >= self.mix.total() - 0.1 {
            self.head = 0.0;
        }
        self.start(cx);
    }
    /// While playing it goes on from there; `play` starts it in any case
    pub fn seek(&mut self, second: f64, play: bool, cx: &mut Context<Self>) {
        self.head = second.max(0.0).min(self.mix.total());
        if self.sound.is_active() || play {
            self.start(cx);
        } else {
            self.warm(cx);
        }
        cx.notify();
    }
    pub fn preview_transition(&mut self, cx: &mut Context<Self>) {
        if let Some(clip) = self.mix.clips.get(self.selected) {
            self.head = (clip.start - 4.0 * self.mix.bar()).max(0.0);
            self.view.reveal(self.head);
            self.start(cx);
        }
    }
    /// The mix was edited, or replaced by undo. The old sound stays until the new is ready
    pub fn sound_changed(&mut self, cx: &mut Context<Self>) {
        match self.sound.state {
            Sound::Silent => (),
            _ if self.mix.clips.is_empty() => self.stop(cx),
            Sound::Loading { from } => self.play_from(from.min(self.mix.total()), cx),
            Sound::Playing(_) => {
                let score = Score::new(&self.mix);
                self.ask("/sound/change", json!({"parts": score.parts()}), Some(score), cx);
            }
        }
    }
    /// The same a little later; what is changed until then goes along
    pub fn redraw_sound(&mut self, after: Duration, cx: &mut Context<Self>) {
        if self.sound.redrawing.is_some() && after == REDRAW_EVERY {
            return;
        }
        self.sound.redrawing = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            let _ = this.update(cx, |me, cx| {
                me.sound.redrawing = None;
                me.sound_changed(cx);
            });
        }));
    }
    /// Keeping the key takes a second or two a track, so what is likely to be played next is made ready beforehand
    pub fn warm(&mut self, cx: &mut Context<Self>) {
        self.sound.warming = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            let _ = this.update(cx, |me, cx| {
                if !me.sound.is_active() {
                    let request = json!({"turn": me.sound.turn, "parts": Score::near(&me.mix, me.head, me.selected)});
                    let backend = me.backend.clone();
                    // What is wrong with a track is told when it is really played
                    cx.background_spawn(async move { drop(backend.ask::<Value>("/sound/warm", &request)) }).detach();
                }
            });
        }));
    }

    /// `score`: what is heard once this is answered
    fn ask(&mut self, path: &'static str, mut request: Value, score: Option<Score>, cx: &mut Context<Self>) {
        self.sound.turn += 1;
        let (backend, turn) = (self.backend.clone(), self.sound.turn);
        request["turn"] = turn.into();
        cx.spawn(async move |this, cx| {
            let reply = cx.background_spawn(async move { backend.ask::<SoundReply>(path, &request) }).await;
            let _ = this.update(cx, |me, cx| {
                if me.sound.turn != turn {
                    return;
                }
                match reply {
                    Ok(reply) => {
                        if let Some(score) = score {
                            me.sound.state = Sound::Playing(score);
                            me.sound.heard = (reply.second, Instant::now());
                        }
                        me.take(reply, cx);
                    }
                    Err(why) => {
                        me.message = why;
                        if matches!(me.sound.state, Sound::Loading { .. }) {
                            me.sound.state = Sound::Silent;
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn take(&mut self, reply: SoundReply, cx: &mut Context<Self>) {
        self.sound.total = reply.total;
        if let Some(error) = reply.error {
            self.message = error;
        }
        if !reply.playing {
            self.sound.looking = None;
            if self.sound.is_playing() {
                self.sound.state = Sound::Silent;
                self.warm(cx);
            }
            return;
        }
        if (self.sound.second() - reply.second).abs() > TOLERANCE {
            self.sound.heard = (reply.second, Instant::now());
        }
        let left = Duration::from_secs_f64((reply.total - reply.second).max(0.0) + 0.02);
        self.sound.looking = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(left.min(LOOK_EVERY)).await;
            let Ok((backend, turn)) = this.update(cx, |me, _| (me.backend.clone(), me.sound.turn)) else { return };
            let reply = cx.background_spawn(async move { backend.ask::<SoundReply>("/sound/state", &json!({"turn": 0})) }).await;
            let _ = this.update(cx, |me, cx| {
                if me.sound.turn == turn {
                    match reply {
                        Ok(reply) => me.take(reply, cx),
                        Err(why) => me.message = why,
                    }
                    cx.notify();
                }
            });
        }));
    }
}
