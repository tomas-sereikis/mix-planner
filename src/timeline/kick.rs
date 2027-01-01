//! Setting the beats of a track by pressing on a kick.
use super::paint::Picture;
use super::places::HEADER;
use crate::planner::Planner;
use crate::ui::look::{self, letters};
use crate::ui::pen::Pen;
use gpui::{rgb, Context};

/// Seconds around the pointer in which the kick is looked for, less than half a beat
const REACH: f64 = 0.1;
/// Pixels a second from which on a kick can be told from the next one, and what it is zoomed to else
const CLOSE: f64 = 40.0;
const CLOSER: f64 = 90.0;

impl Picture {
    pub(super) fn pointed_kick(&self, pen: &mut Pen) {
        let Some((j, (played, _), _)) = self.picking else { return };
        let x = self.view.x_of(self.mix.from_played(&self.mix.clips[j], played));
        let (top, height) = (self.lanes.top(j) + HEADER, self.lanes.lane - HEADER - 1.0);
        let close = self.view.scale >= CLOSE;
        if close {
            pen.rect([x - 1.0, top, 3.0, height], rgb(look::PLAY));
        }
        let text = if close { "Press on the kick where a 32 begins" } else { "Press to zoom in on the kicks here" };
        pen.tag(text, [x + 8.0, top + (height - 20.0) / 2.0, 20.0], letters(12.0, look::ON_LIT).bold(), rgb(look::PLAY));
    }
}

impl Planner {
    /// Where the strongest attack in the lows is near a place of clip j
    pub(super) fn kick_at(&self, j: usize, x: f64) -> f64 {
        let clip = &self.mix.clips[j];
        let Some(wave) = self.waves.get(&clip.track.file).filter(|_| self.view.scale >= CLOSE) else { return x };
        let level = |x: f64| {
            let frame = self.mix.to_track(clip, self.view.second_at(x)) * wave.fps;
            let at = |band: &[u8]| band.get(frame.max(0.0) as usize).map_or(0.0, |v| f64::from(*v));
            at(&wave.bands[0]) + 0.5 * at(&wave.bands[1])
        };
        // A frame of the wave is 5 ms
        let step = self.view.scale / wave.fps;
        let reach = REACH * self.view.scale;
        let places = (0..=(2.0 * reach / step) as usize).map(|i| x - reach + i as f64 * step);
        let rise = |x: f64| level(x + step) - level(x - 2.0 * step);
        places.max_by(|a, b| rise(*a).total_cmp(&rise(*b))).filter(|x| rise(*x) > 8.0).unwrap_or(x)
    }
    pub(super) fn press_kick(&mut self, j: usize, x: f64, cx: &mut Context<Self>) {
        if self.view.scale < CLOSE {
            return self.zoom(CLOSER / self.view.scale, x, cx);
        }
        let second = self.view.second_at(self.kick_at(j, x));
        self.set_beats(j, self.mix.to_track(&self.mix.clips[j], second), cx);
    }
}
