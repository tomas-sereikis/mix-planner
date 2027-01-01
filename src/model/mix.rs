use super::levels::{incoming, outgoing};
use super::{nearest, Clip, Gains, TempoPoint, Track, EPS};
use crate::music::speed::{SpeedCurve, SpeedPoint};

const DEFAULT_BPM: f64 = 128.0;
pub const SLOWEST: f64 = 60.0;
pub const FASTEST: f64 = 220.0;

/// A change of tempo as it lies in the mix
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedTempo {
    pub clip: usize,
    /// Its place among the clip's points
    pub index: usize,
    pub point: TempoPoint,
    pub second: f64,
}

/// The mix itself: positions, snapping to the 32s, tempo and EQ. A copy of it is a step of undo.
/// Its seconds are those at the starting tempo, so a beat is equally long everywhere, also where the tempo changes;
/// `to_clock` and `from_clock` give real time.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mix {
    pub clips: Vec<Clip>,
    /// Master BPM at the start; none: the first track's
    pub tempo: Option<f64>,
    /// Changes of tempo that are in use, in order
    points: Vec<PlacedTempo>,
    speeds: SpeedCurve,
}

impl Mix {
    pub fn bpm(&self) -> f64 {
        self.tempo.or(self.clips.first().map(|c| c.track.bpm)).unwrap_or(DEFAULT_BPM)
    }
    /// Seconds of a bar at the master tempo
    pub fn bar(&self) -> f64 {
        240.0 / self.bpm()
    }
    pub fn total(&self) -> f64 {
        self.clips.last().map_or(0.0, |c| c.end)
    }
    pub fn tempo_points(&self) -> &[PlacedTempo] {
        &self.points
    }
    /// Master BPM at a mix second
    pub fn bpm_at(&self, second: f64) -> f64 {
        self.bpm() * self.speeds.speed_at(second)
    }
    /// Real time from the start of the mix
    pub fn to_clock(&self, second: f64) -> f64 {
        self.speeds.time_of(second)
    }
    pub fn from_clock(&self, time: f64) -> f64 {
        self.speeds.place_at(time)
    }
    /// The clip heard at a mix second; in a transition the incoming one, after the end the last one
    pub fn clip_at(&self, second: f64) -> Option<&Clip> {
        self.clips.iter().rev().find(|c| c.start <= second + EPS).or(self.clips.first())
    }
    /// Track seconds per mix second: a slower track runs faster to reach the master tempo
    pub fn rate(&self, track: &Track) -> f64 {
        self.bpm() / track.bpm
    }
    pub fn overlap_seconds(&self, clip: &Clip) -> f64 {
        clip.overlap * self.bar()
    }
    pub fn to_track(&self, clip: &Clip, second: f64) -> f64 {
        clip.repeats().heard(self.to_played(clip, second))
    }
    /// Where a track second is first heard
    pub fn to_mix(&self, clip: &Clip, track_second: f64) -> f64 {
        self.from_played(clip, clip.repeats().played(track_second))
    }
    /// The same with the repeats of its loops counted as seconds of the track
    pub fn to_played(&self, clip: &Clip, second: f64) -> f64 {
        clip.from + (second - clip.start) * self.rate(&clip.track)
    }
    pub fn from_played(&self, clip: &Clip, played: f64) -> f64 {
        clip.start + (played - clip.from) / self.rate(&clip.track)
    }

    /* ---------- order and positions ---------- */

    /// Never more than two tracks at once: a track starts after the one before the last has ended
    pub fn layout(&mut self) {
        for j in 0..self.clips.len() {
            let clip = &self.clips[j];
            let length = clip.length() / self.rate(&clip.track);
            let (mut start, mut overlap) = (0.0, clip.overlap);
            if j > 0 {
                let before = self.clips[j - 1].end;
                let room = length.min(before - self.earliest(j));
                overlap = overlap.clamp(0.0, (room / self.bar() + 1e-6).floor().max(0.0));
                start = before - overlap * self.bar();
            }
            let clip = &mut self.clips[j];
            (clip.start, clip.end, clip.overlap) = (start, start + length, overlap);
        }
        self.place_tempo();
    }
    pub(super) fn earliest(&self, j: usize) -> f64 {
        self.clips[j - 1].start.max(if j > 1 { self.clips[j - 2].end } else { 0.0 })
    }
    pub fn add(&mut self, track: Track, at: usize) {
        self.clips.insert(at, Clip::new(track));
        self.layout();
    }
    pub fn remove(&mut self, j: usize) {
        self.clips.remove(j);
        self.layout();
    }
    /// Returns the clip's new index
    pub fn move_clip(&mut self, j: usize, by: isize) -> usize {
        let Some(to) = j.checked_add_signed(by).filter(|&to| to < self.clips.len()) else { return j };
        let clip = self.clips.remove(j);
        self.clips.insert(to, clip);
        self.layout();
        to
    }
    /// After undo: each clip is the one that had its track before, so that what plays is found again
    pub fn take_ids(&mut self, old: &Self) {
        let mut taken = Vec::new();
        for clip in &mut self.clips {
            if let Some(was) = old.clips.iter().find(|c| c.track.file == clip.track.file && !taken.contains(&c.id)) {
                clip.id = was.id;
                taken.push(was.id);
            }
        }
    }
    /// A track's analysis arrived or its grid was moved: clips that were not cut by hand follow it
    pub fn regrid(&mut self, track: &Track) {
        for clip in self.clips.iter_mut().filter(|c| c.track.file == track.file) {
            let old = std::mem::replace(&mut clip.track, track.clone());
            let anew = clip.count_anew(&old, true);
            clip.settle_loops();
            if !clip.trimmed {
                clip.use_whole();
                continue;
            }
            // Cut by hand on the old beats: to the nearest of the new ones
            let beats = track.lines(1);
            for end in [&mut clip.from, &mut clip.to] {
                let near = nearest(beats.iter().copied(), *end).unwrap_or(*end);
                if anew || (near - *end).abs() > 0.1 * track.beat() {
                    *end = near;
                }
            }
        }
        self.layout();
    }

    /* ---------- tempo ---------- */

    fn place_tempo(&mut self) {
        let mut points: Vec<PlacedTempo> = Vec::new();
        for (j, clip) in self.clips.iter().enumerate() {
            points.extend(
                clip.tempo
                    .iter()
                    .enumerate()
                    .map(|(index, &point)| PlacedTempo { clip: j, index, point, second: self.to_mix(clip, point.at) })
                    .filter(|p| p.second >= clip.start - EPS && p.second <= clip.end + EPS),
            );
        }
        points.sort_by(|a, b| a.second.total_cmp(&b.second));
        let bpm = self.bpm();
        let changes = points.iter().map(|p| SpeedPoint { x: p.second, speed: p.point.bpm / bpm });
        self.speeds = SpeedCurve::new([SpeedPoint { x: 0.0, speed: 1.0 }].into_iter().chain(changes).collect());
        self.points = points;
    }
    fn snap_tempo(&self, clip: &Clip, second: f64) -> f64 {
        let (repeats, played) = (clip.repeats(), self.to_played(clip, second));
        // A tempo belongs to the music: in a loop it is that of its first pass
        let at = nearest(clip.track.lines(4).into_iter().map(|line| repeats.played(line)), played).unwrap_or(played);
        repeats.heard(at).max(clip.from).min(clip.to)
    }
    /// Adds a place where the tempo can be set, without changing it yet. It belongs to the track heard there
    pub fn add_tempo(&mut self, second: f64) -> Option<PlacedTempo> {
        let j = self.clips.iter().position(|c| c.covers(second))?;
        let clip = &self.clips[j];
        let at = if second < EPS { clip.from } else { self.snap_tempo(clip, second) };
        let bpm = (self.bpm_at(self.to_mix(clip, at)) * 10.0).round() / 10.0;
        let index = clip.tempo.len();
        self.clips[j].tempo.push(TempoPoint { at, bpm });
        self.layout();
        self.points.iter().find(|p| (p.clip, p.index) == (j, index)).copied()
    }
    /// Moves it to the nearest 4 beats within its track; one at the start of the mix stays there
    pub fn set_tempo(&mut self, placed: PlacedTempo, second: f64, bpm: f64) {
        let clip = &self.clips[placed.clip];
        let mut at = clip.tempo[placed.index].at;
        if self.to_mix(clip, at) >= EPS {
            at = self.snap_tempo(clip, second);
        }
        self.clips[placed.clip].tempo[placed.index] = TempoPoint { at, bpm: bpm.clamp(SLOWEST, FASTEST) };
        self.layout();
    }
    pub fn remove_tempo(&mut self, placed: PlacedTempo) {
        self.clips[placed.clip].tempo.remove(placed.index);
        self.layout();
    }
    /// How fast a clip's track is played at each of its played seconds
    pub fn speed_of(&self, clip: &Clip) -> SpeedCurve {
        let rate = self.rate(&clip.track);
        let point = |second: f64, speed: f64| SpeedPoint { x: self.to_played(clip, second), speed: speed * rate };
        let edge = |second: f64| point(second, self.speeds.speed_at(second));
        let inside = self.speeds.points().iter().filter(|p| p.x > clip.start && p.x < clip.end).map(|p| point(p.x, p.speed));
        SpeedCurve::new([edge(clip.start)].into_iter().chain(inside).chain([edge(clip.end)]).collect())
    }

    /* ---------- sound ---------- */

    /// EQ and volume of clip j at a mix second
    pub fn gains(&self, j: usize, second: f64) -> Gains {
        let clip = &self.clips[j];
        if !clip.covers(second) {
            return [0.0; 4];
        }
        let mut gains = [1.0; 4];
        if j > 0 && clip.overlap > 0.0 && second < clip.start + self.overlap_seconds(clip) {
            gains = incoming((second - clip.start) / self.overlap_seconds(clip), clip.swap, &clip.levels);
        }
        if let Some(next) = self.clips.get(j + 1).filter(|n| n.overlap > 0.0 && second > n.start) {
            let out = outgoing(((second - next.start) / self.overlap_seconds(next)).min(1.0), next.swap, &next.levels);
            gains = std::array::from_fn(|i| gains[i] * out[i]);
        }
        gains
    }
}
