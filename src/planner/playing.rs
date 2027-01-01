use super::tracks::AWAY;
use super::Planner;
use crate::music::speed::SpeedCurve;
use crate::play::{Part, Pitch, Player, Request, Start, Status};
use crate::score::Score;
use gpui::{AppContext, Context, Task};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Between two looks at what is really heard
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// Seconds by which the shown place may be off: correcting less would only make it tremble
const TOLERANCE: f64 = 0.008;
/// Between two changes of the sound while something is dragged
pub const REDRAW_EVERY: Duration = Duration::from_millis(30);

/// A third in, a club track is usually past its intro
const USUAL_SHARE: f64 = 0.33;

pub enum Sound {
    Silent,
    Loading {
        from: f64,
    },
    Playing(Score),
    /// Quick listening to one track of the library, outside the mix
    Listening {
        file: String,
        loading: bool,
    },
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
    /// The mix plays or is about to
    pub fn is_active(&self) -> bool {
        matches!(self.state, Sound::Loading { .. } | Sound::Playing(_))
    }
    pub fn is_playing(&self) -> bool {
        matches!(self.state, Sound::Playing(_))
    }
    /// The file that is listened to aside
    pub fn listened(&self) -> Option<&String> {
        if let Sound::Listening { file, .. } = &self.state {
            Some(file)
        } else {
            None
        }
    }
    /// How far it is, 0..1; none while it is loaded
    pub fn listened_share(&self) -> Option<f64> {
        matches!(self.state, Sound::Listening { loading: false, .. }).then(|| self.second() / self.total.max(1.0))
    }
    /// Second of the score being heard
    fn second(&self) -> f64 {
        (self.heard.0 + self.heard.1.elapsed().as_secs_f64()).min(self.total)
    }
}

impl Planner {
    /// Moves the playhead to what is heard
    pub fn follow_sound(&mut self, cx: &mut Context<Self>) {
        // A playhead held by the mouse stays there
        if let (Sound::Playing(score), false) = (&self.sound.state, self.is_scrubbing()) {
            self.head = score.second_at(&self.mix, self.sound.second());
            self.follow_head(cx);
        }
    }
    /// Tracks the player has in the memory
    pub fn held_tracks(&self) -> usize {
        self.backend.player().status().held
    }
    pub fn start(&mut self, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return;
        }
        let files: Vec<String> = self.mix.clips.iter().filter(|c| !c.track.is_silent()).map(|c| c.track.file.clone()).collect();
        if files.iter().any(|f| self.ask_to_open(f, cx)) {
            return;
        }
        self.view.away = false;
        self.play_from(self.head, cx);
    }
    fn play_from(&mut self, from: f64, cx: &mut Context<Self>) {
        let score = Score::new(&self.mix);
        self.sound.state = Sound::Loading { from };
        let (parts, start) = (score.parts(), Start::Second(self.mix.to_clock(from)));
        self.ask(Some(Sound::Playing(score)), cx, move |player, turn| player.play(Request { turn, parts }, start));
        cx.notify();
    }
    /// Quick listening takes over from the mix. `share`: 0..1 of the track
    pub fn listen(&mut self, file: &str, share: Option<f64>, cx: &mut Context<Self>) {
        if self.ask_to_open(file, cx) {
            return;
        }
        if self.track(file).is_some_and(|t| t.away) {
            return self.say(AWAY, cx);
        }
        let file = file.to_string();
        self.sound.state = Sound::Listening { file: file.clone(), loading: true };
        let semitones = self.tuned(&file);
        let parts = vec![Part {
            file: file.clone(),
            repeats: Default::default(),
            tempos: Default::default(),
            speed: SpeedCurve::constant(1.0),
            at: 0.0,
            from: 0.0,
            to: None,
            fades: Vec::new(),
            gain: 1.0,
            pitch: Pitch(if semitones == 0 { Vec::new() } else { vec![(0.0, semitones)] }),
        }];
        let start = Start::Share(share.unwrap_or(USUAL_SHARE));
        self.ask(Some(Sound::Listening { file, loading: false }), cx, move |player, turn| player.play(Request { turn, parts }, start));
        cx.notify();
    }
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.sound.state, Sound::Silent) {
            self.sound.state = Sound::Silent;
            self.ask(None, cx, |player, turn| {
                player.stop(turn);
                Ok(player.status())
            });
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
        self.follow_head(cx);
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
            Sound::Silent | Sound::Listening { .. } => (),
            _ if self.mix.clips.is_empty() => self.stop(cx),
            Sound::Loading { from } => self.play_from(from.min(self.mix.total()), cx),
            Sound::Playing(_) => {
                let score = Score::new(&self.mix);
                let parts = score.parts();
                self.ask(Some(Sound::Playing(score)), cx, move |player, turn| player.change(Request { turn, parts }));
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
                    let (parts, backend) = (Score::near(&me.mix, me.head, me.selected), me.backend.clone());
                    // What is wrong with a track is told when it is really played
                    cx.background_spawn(async move { backend.player().warm(parts) }).detach();
                }
            });
        }));
    }

    /// `then`: what is heard once this is done
    fn ask(&mut self, then: Option<Sound>, cx: &mut Context<Self>, request: impl FnOnce(&Player, u64) -> Result<Status, String> + Send + 'static) {
        self.sound.turn += 1;
        let (backend, turn) = (self.backend.clone(), self.sound.turn);
        cx.spawn(async move |this, cx| {
            let reply = cx.background_spawn(async move { request(backend.player(), turn) }).await;
            let _ = this.update(cx, |me, cx| {
                if me.sound.turn != turn {
                    return;
                }
                match reply {
                    Ok(reply) => {
                        if let Some(state) = then {
                            me.sound.state = state;
                            me.sound.heard = (reply.second, Instant::now());
                        }
                        me.take(reply, cx);
                    }
                    Err(why) => {
                        if !me.sound.is_playing() {
                            me.sound.state = Sound::Silent;
                        }
                        me.say(why, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn take(&mut self, reply: Status, cx: &mut Context<Self>) {
        self.sound.total = reply.total;
        if let Some(error) = reply.error {
            self.say(error, cx);
        }
        if !reply.playing {
            self.sound.looking = None;
            if !matches!(self.sound.state, Sound::Silent) {
                self.sound.state = Sound::Silent;
                self.warm(cx);
                cx.notify();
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
            let reply = cx.background_spawn(async move { backend.player().status() }).await;
            let _ = this.update(cx, |me, cx| {
                if me.sound.turn == turn {
                    me.take(reply, cx);
                }
            });
        }));
    }
}
