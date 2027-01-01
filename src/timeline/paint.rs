use super::hit::{buttons, Button, Hit, BUTTON, SPACE};
use super::places::{edge_x, level_clip, level_second, span, Lanes, GAP, HEADER, RULER};
use super::tempo::{places, Range};
use super::tiles::Tiles;
use super::Tool;
use crate::backend::Wave;
use crate::model::{relate, usual, Edge, LevelName, Mix, EPS, LEVELS};
use crate::planner::{Planner, Shown, View};
use crate::ui::look::{self, clock, deck, faint, key_tone, letters};
use crate::ui::pen::Pen;
use gpui::{rgb, App, Bounds, Pixels, RenderImage, Window};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// Pixels between two transitions that MIX OUT of one and MIX IN of the other need
const ROOM_FOR_TIMES: f64 = 190.0;
const RULER_STEPS: [f64; 10] = [1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0];
/// Below this confidence the 32s are marked as unsure
const UNSURE: f64 = 0.25;
const WHITE: u32 = 0xffffff;

/// Everything that one frame shows
pub struct Picture {
    pub mix: Mix,
    pub view: View,
    pub lanes: Lanes,
    pub shown: Shown,
    pub waves: HashMap<String, Arc<Wave>>,
    pub failed: HashSet<String>,
    covers: HashMap<String, Arc<RenderImage>>,
    selected: usize,
    head: f64,
    head_x: f64,
    pub(super) hover: Hit,
    /// Where the mouse is, from the left, unless a menu is open
    pub(super) pointer: Option<f64>,
    pub(super) held: Option<Hit>,
    /// The loop that was pressed or made last
    pub(super) chosen: Option<(usize, usize)>,
    /// A clip, played seconds of it, and whether they are held by the mouse
    pub(super) picking: Option<(usize, (f64, f64), bool)>,
    pub(super) tool: Tool,
    range: Range,
    /// Where a track carried from the list would land
    landing: Option<f64>,
    pub tiles: Rc<RefCell<Tiles>>,
}
/// Width of the sign for a playhead that is not on the screen, and where it stands then
pub const AWAY: f64 = 62.0;
pub fn away(x: f64, width: f64) -> Option<f64> {
    if x < 0.0 {
        Some(2.0)
    } else {
        (x > width).then_some(width - AWAY - 2.0)
    }
}
/// Where a sign that can be pressed was painted in a title line: what it is, left and right
pub type KeyPlace = (Hit, f64, f64);

impl Picture {
    /// `density`: pixels of the screen in one of ours
    pub fn of(p: &Planner, density: f64, tiles: Rc<RefCell<Tiles>>) -> Self {
        // By whole pixels: at parts of one the thin peaks of a waveform would tremble as it runs along
        let mut view = p.view.clone();
        view.scroll = (view.scroll * density).round() / density;
        Self {
            mix: p.mix.clone(),
            // It stands still in the middle, so it does not take the steps of the rest
            head_x: p.view.x_of(p.head),
            view,
            lanes: Lanes::of(p.view.height),
            shown: p.shown,
            waves: p.waves.clone(),
            failed: p.failed.clone(),
            covers: p.mix.clips.iter().filter_map(|c| Some((c.track.file.clone(), p.rows.cover(&c.track.file)?))).collect(),
            selected: p.selected,
            head: p.head,
            hover: p.hover,
            pointer: p.pointer.filter(|_| p.menu.is_none()).map(|(x, _)| x),
            held: p.hold.as_ref().map(|h| h.hit()),
            chosen: p.chosen_loop(),
            picking: p.picking(),
            tool: p.looping.tool,
            range: p.range,
            landing: p.carried.as_ref().and_then(|c| c.place).map(|(_, x)| x),
            tiles,
        }
    }

    pub fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) -> Vec<KeyPlace> {
        let (width, height) = (self.view.width, self.view.height);
        let mut keys = Vec::new();
        let look = [self.view.scale, f64::from(window.scale_factor()), height];
        self.tiles.borrow_mut().begin(&self.mix, look, window, cx);
        Pen { window, cx, origin: bounds.origin }.within([0.0, 0.0, width, height], |pen| {
            pen.rect([0.0, 0.0, width, height], rgb(look::BACKGROUND));
            if self.mix.clips.is_empty() {
                return self.empty(pen);
            }
            self.ruler(pen);
            for (j, name) in ["A", "B"].into_iter().enumerate() {
                pen.rect([0.0, self.lanes.top(j) + self.lanes.lane - 1.0, width, 1.0], rgb(0x191919));
                pen.text(name, [4.0, self.lanes.top(j) + 4.0, 13.0], letters(10.0, 0x555555).bold());
            }
            let transitions: Vec<usize> = (1..self.mix.clips.len()).filter(|&j| self.mix.clips[j].overlap > 0.0 && self.is_seen(j)).collect();
            transitions.iter().for_each(|&j| self.transition(pen, j));
            for j in (0..self.mix.clips.len()).filter(|&j| self.is_seen(j)) {
                keys.extend(self.clip(pen, j));
            }
            transitions.iter().for_each(|&j| self.swap(pen, j));
            self.buttons(pen);
            self.picked_bars(pen);
            transitions.iter().for_each(|&j| self.levels(pen, j));
            if self.shown == Shown::Key {
                (0..self.mix.clips.len()).filter(|&j| self.is_seen(j)).for_each(|j| self.key_lines(pen, j));
            }
            if self.shown == Shown::Tempo {
                self.tempo(pen);
            }
            self.playhead(pen);
            self.title(pen);
            self.landing(pen);
        });
        keys
    }

    fn empty(&self, pen: &mut Pen) {
        let lines = ["Drag a track here from the list below, or select it and press Enter.", "After the first track the list shows what fits next."];
        for (i, line) in lines.into_iter().enumerate() {
            let look = letters(14.0, 0x777777);
            let x = (self.view.width - pen.width(line, look)) / 2.0;
            pen.text(line, [x, self.view.height / 2.0 - 24.0 + 24.0 * i as f64, 24.0], look);
        }
        self.landing(pen);
    }
    fn landing(&self, pen: &mut Pen) {
        if let Some(x) = self.landing {
            pen.rect([x - 5.0, RULER, 11.0, self.view.height], faint(look::GOOD, 0.18));
            pen.rect([x - 1.0, RULER, 3.0, self.view.height], rgb(look::GOOD));
        }
    }
    /// Whether any of a clip or of the times beside it is on the screen
    fn is_seen(&self, j: usize) -> bool {
        let (left, right) = span(&self.mix, &self.view, j);
        right > -ROOM_FOR_TIMES && left < self.view.width + ROOM_FOR_TIMES
    }
    /// The loop under the pointer or held by it
    pub(super) fn touched(&self) -> Option<(usize, usize)> {
        self.held.unwrap_or(self.hover).on_loop()
    }
    pub(super) fn is_on(&self, hit: Hit) -> bool {
        self.held.map_or(self.hover == hit, |held| held == hit)
    }

    fn ruler(&self, pen: &mut Pen) {
        pen.rect([0.0, 0.0, self.view.width, RULER - 1.0], rgb(0x161616));
        // Real time: where the tempo changes the marks stand closer or wider
        let step = RULER_STEPS.into_iter().find(|s| s * self.view.scale >= 70.0).unwrap_or(600.0);
        let first = (self.mix.to_clock(self.view.second_at(-60.0).max(0.0)) / step).floor();
        let last = self.mix.to_clock(self.mix.total()) + step;
        for second in (0..).map(|i| (first + f64::from(i)) * step).take_while(|&s| s <= last) {
            let x = self.view.x_of(self.mix.from_clock(second));
            if x > self.view.width {
                break;
            }
            pen.rect([x, 5.0, 1.0, 19.0], rgb(0x444444));
            pen.text(clock(second), [x + 5.0, 4.0, 15.0], letters(11.0, 0x8a8a8a).mono());
        }
    }

    /* ---------- transitions ---------- */

    fn transition(&self, pen: &mut Pen, j: usize) {
        let (mix, view, y) = (&self.mix, &self.view, self.lanes.between());
        let clip = &mix.clips[j];
        let (x, width) = (view.x_of(clip.start), mix.overlap_seconds(clip) * view.scale);
        let selected = j == self.selected;
        let place = [x, RULER, width, self.lanes.both()];
        pen.rect(place, if selected { faint(look::DECK_B, 0.08) } else { faint(WHITE, 0.035) });
        pen.dashed_sides(place, rgb(if selected { look::DECK_B } else { 0x666666 }));

        let (from, to) = &mix.meeting_keys(j);
        let name = |key: &str| if key.is_empty() { "?".to_string() } else { key.to_string() };
        let keys = format!("{}→{}  ", name(from), name(to));
        let (on32, color) = match mix.off_by(j) {
            0 => ("32 ✓".to_string(), look::GOOD),
            off => (format!("32 +{off}"), if off % 4 > 0 { look::BAD } else { 0xbbbbbb }),
        };
        let bold = |color| letters(11.0, color).bold();
        let long = pen.width(&keys, bold(0)) + pen.width(&on32, bold(0)) + 14.0;
        pen.rounded([x + 5.0, y + 1.0, long, GAP - 2.0], 2.0, rgb(look::BACKGROUND));
        pen.frame([x + 5.0, y + 1.0, long, GAP - 2.0], 2.0, rgb(if selected { look::DECK_B } else { 0x444444 }));
        let after = pen.text(keys, [x + 12.0, y, GAP], bold(key_tone(relate(from, to))));
        pen.text(on32, [x + 12.0 + after, y, GAP], bold(color));

        // When the incoming track starts and the outgoing one is gone
        let room = |seconds: f64| seconds * view.scale >= ROOM_FOR_TIMES;
        let (dim, bright) = (letters(11.0, 0x999999), letters(11.0, WHITE).bold());
        if room(clip.start - if j > 1 { mix.clips[j - 2].end } else { 0.0 }) {
            let time = clock(mix.to_clock(clip.start));
            let long = pen.width("MIX IN ", dim) + pen.width(&time, bright);
            let after = pen.text("MIX IN ", [x - 7.0 - long, y, GAP], dim);
            pen.text(time, [x - 7.0 - long + after, y, GAP], bright);
        }
        let out = mix.clips[j - 1].end;
        if room(mix.clips.get(j + 1).map_or(f64::INFINITY, |next| next.start) - out) {
            // A short transition is narrower than its keys
            let x = (x + width).max(x + 5.0 + long) + 7.0;
            let after = pen.text("MIX OUT ", [x, y, GAP], dim);
            pen.text(clock(mix.to_clock(out)), [x + after, y, GAP], bright);
        }
    }
    /// The line where the bass changes over
    fn swap(&self, pen: &mut Pen, j: usize) {
        let x = self.view.x_of(self.mix.swap_second(j));
        pen.rect([x, RULER, 2.0, self.lanes.both()], rgb(WHITE));
        let y = self.lanes.between() + 2.0;
        pen.rect([x - 6.0, y, 14.0, GAP - 4.0], rgb(WHITE));
        let middle = (x + 1.0, y + GAP / 2.0 - 2.0);
        let corners = [(0.0, -4.5), (4.5, 0.0), (0.0, 4.5), (-4.5, 0.0)];
        pen.fill_path(corners.map(|(dx, dy)| (middle.0 + dx, middle.1 + dy)), rgb(0));
    }
    /// Handles of the shown band: the incoming track's on the left of the line, the outgoing one's on the right
    fn levels(&self, pen: &mut Pen, j: usize) {
        let Shown::Band(band) = self.shown else { return };
        let color = look::band(self.shown).1;
        for name in LEVELS {
            let level = self.mix.clips[j].levels[band as usize].get(name);
            let (x, y) = (self.view.x_of(level_second(&self.mix, j, name)), self.lanes.volume_y(level_clip(j, name), level));
            let on = self.is_on(Hit::Level(j, name));
            pen.circle(x, y, 6.5, rgb(if on { WHITE } else { color }));
            if on || level != usual()[band as usize].get(name) {
                let (text, look) = (format!("{:.0}%", level * 100.0), letters(11.0, color).bold());
                let right = matches!(name, LevelName::InFrom | LevelName::OutLevel);
                let x = if right { x + 9.0 } else { x - 19.0 - pen.width(&text, look) };
                pen.tag(&text, [x, y - 8.0, 16.0], look, faint(0, 0.8));
            }
        }
    }

    /* ---------- clips ---------- */

    fn clip(&self, pen: &mut Pen, j: usize) -> Vec<KeyPlace> {
        let (left, right) = span(&self.mix, &self.view, j);
        let (top, lane) = (self.lanes.top(j), self.lanes.lane);
        let selected = j == self.selected || j + 1 == self.selected;
        pen.rounded([left, top, right - left, lane], 2.0, rgb(0x121212));
        let key = self.header(pen, j, (left, right));
        self.wave(pen, j);
        let border = if self.held == Some(Hit::Clip(j)) {
            WHITE
        } else if selected {
            0x888888
        } else {
            0x3a3a3a
        };
        pen.frame([left, top, right - left, lane], 2.0, rgb(border));
        for edge in [Edge::Start, Edge::End] {
            self.edge(pen, j, edge, edge_x((left, right), edge));
        }
        self.tempo_change(pen, j);
        self.cuts(pen, j);
        self.loops(pen, j);
        key
    }
    /// Name, key and tempo stay on the screen while any of the clip does
    fn header(&self, pen: &mut Pen, j: usize, (left, right): (f64, f64)) -> Vec<KeyPlace> {
        let clip = &self.mix.clips[j];
        let (track, top) = (&clip.track, self.lanes.top(j));
        let (from, to) = (left.max(0.0) + 8.0, right.min(self.view.width) - 8.0);
        if to <= from {
            return Vec::new();
        }
        let bpm = self.mix.bpm_at(clip.start);
        let sign = self.tempo_sign(j);
        let bold = letters(11.0, look::ON_LIT).bold();
        let tempo = if let Some((_, held)) = &sign {
            held.clone()
        } else if (track.bpm - bpm).abs() > 0.05 {
            format!("{:.1} → {bpm:.1}", track.bpm)
        } else {
            format!("{:.1}", track.bpm)
        };
        let (title, dim, strong) = (format!("{}. {}", j + 1, track.title), letters(12.0, 0x999999), letters(12.0, WHITE).semibold());
        let unsure = track.confidence.is_some_and(|c| c < UNSURE);
        let (volume, volume_look, volume_on) = self.volume_sign(j);
        let mut places = Vec::new();
        pen.within([from, top, to - from, HEADER], |pen| {
            let mut x = from;
            if let Some(cover) = self.covers.get(&track.file) {
                pen.image([x, top + 2.0, 16.0, 16.0], 1.0, cover);
                x += 24.0;
            }
            // Names shorten first, the artist's sooner; tempo and key stay
            let mut heard: Vec<String> = clip.key_parts().iter().map(|p| crate::model::transposed(&track.key, p.semitones)).collect();
            heard.dedup();
            let changes = sign.as_ref().map_or(0.0, |(text, _)| pen.width(text, bold) + 18.0);
            let (key_sign, changed) = (heard.join("→"), clip.is_transposed());
            let key = if track.key.is_empty() { 0.0 } else { pen.width(&key_sign, strong) + 10.0 + 8.0 };
            let rest = key + changes + pen.width(&tempo, dim) + 8.0 + pen.width(&volume, volume_look) + 18.0 + if unsure { 30.0 } else { 0.0 };
            let (wide, by) = (pen.width(&title, strong), pen.width(&track.artist, dim));
            let missing = (wide + by + 16.0 - (to - x - rest)).max(0.0);
            let from_artist = (missing * 4.0 * by / (4.0 * by + wide).max(1.0)).max(missing - wide).min(by);
            x += pen.short(&title, wide - (missing - from_artist) + 0.5, [x, top, HEADER], strong) + 8.0;
            if key > 0.0 {
                let on = self.is_on(Hit::Button(j, Button::Key));
                let long = pen.tag(
                    &key_sign,
                    [x, top + 2.0, 16.0],
                    strong,
                    rgb(if on {
                        0x666666
                    } else if changed {
                        0x59407d
                    } else {
                        0x3a3a3a
                    }),
                );
                places.push((Hit::Button(j, Button::Key), x, x + long));
                x += long + 8.0;
            }
            let artist = pen.short(&track.artist, by - from_artist + 0.5, [x, top, HEADER], dim);
            x += if artist > 0.0 { artist + 8.0 } else { 0.0 };
            if let Some((text, _)) = &sign {
                let long = pen.tag(text, [x, top + 2.0, 16.0], bold, rgb(if self.is_on(Hit::Tempo(j)) { WHITE } else { look::ENERGY }));
                places.push((Hit::Tempo(j), x, x + long));
                x += long + 8.0;
            }
            x += pen.text(tempo, [x, top, HEADER], dim) + 8.0;
            let long = pen.tag(&volume, [x, top + 2.0, 16.0], volume_look, rgb(if volume_on { 0x555555 } else { 0x2a2a2a }));
            places.push((Hit::Volume(j), x, x + long));
            x += long + 8.0;
            if unsure {
                pen.text("32?", [x, top, HEADER], letters(12.0, look::ENERGY));
            }
        });
        places
    }
    /// A grip to cut the clip with, and how much was cut off
    fn edge(&self, pen: &mut Pen, j: usize, edge: Edge, x: f64) {
        let clip = &self.mix.clips[j];
        let (top, lane) = (self.lanes.top(j), self.lanes.lane);
        let start = edge == Edge::Start;
        if self.is_on(Hit::Edge(j, edge)) {
            pen.rect([if start { x } else { x - 12.0 }, top, 12.0, lane], faint(WHITE, 0.3));
        }
        pen.rect([if start { x } else { x - 3.0 }, top, 3.0, lane], rgb(deck(j)));
        let grip = if start { x + 5.0 } else { x - 9.0 };
        for line in [grip, grip + 3.0] {
            pen.rect([line, top + lane / 2.0 - 3.0, 1.0, 26.0], rgb(0xdddddd));
        }
        let away = if start { clip.from } else { clip.track.len - clip.to };
        if clip.trimmed && away >= 1.0 {
            let (text, look) = (format!("−{}", clock(away)), letters(11.0, 0xcccccc));
            let long = pen.width(&text, look) + 10.0;
            pen.tag(&text, [if start { x + 9.0 } else { x - 9.0 - long }, top + lane - 20.0, 16.0], look, faint(0, 0.8));
        }
    }
    /// The buttons of the clip under the pointer
    fn buttons(&self, pen: &mut Pen) {
        let Some(j) = self.hover.clip().filter(|&j| self.held.is_none() && j < self.mix.clips.len() && !matches!(self.hover, Hit::Overlap(_))) else { return };
        let (first, buttons) = buttons(&self.mix, &self.view, j);
        let top = self.lanes.top(j);
        let right = span(&self.mix, &self.view, j).1.min(self.view.width);
        pen.rect([first, top + 1.0, right - first - 3.0, HEADER - 1.0], rgb(0x2b2b2b));
        pen.text("32", [first + 8.0 + 2.0 * (BUTTON + SPACE), top, HEADER], letters(11.0, 0x999999));
        for (button, x) in buttons {
            let on = self.hover == Hit::Button(j, button);
            let ground = match (on, button) {
                (true, Button::Remove) => look::BAD,
                (true, _) => 0x555555,
                _ => 0x3a3a3a,
            };
            pen.rounded([x, top + 2.0, BUTTON, 16.0], 2.0, rgb(ground));
            let sign = match button {
                Button::Loop => "↺",
                Button::Beats => "♩",
                Button::GridBack => "◀",
                Button::GridForward => "▶",
                Button::Earlier => "⇤",
                Button::Later => "⇥",
                Button::Show => "☰",
                Button::Alike => "≈",
                Button::Remove | Button::Key => "×",
            };
            let look = letters(11.0, if on { WHITE } else { 0xdddddd });
            let width = pen.width(sign, look);
            pen.text(sign, [x + (BUTTON - width) / 2.0, top + 2.0, 16.0], look);
        }
    }

    /* ---------- over everything ---------- */

    fn tempo(&self, pen: &mut Pen) {
        let color = look::band(self.shown).1;
        pen.rect([0.0, RULER, self.view.width, self.lanes.both()], faint(0, 0.35));
        let places = places(&self.mix);
        let corner = |second: f64, bpm: f64| (self.view.x_of(second), self.range.y_of(bpm, self.lanes));
        let end = corner(self.mix.total(), self.mix.bpm_at(self.mix.total()));
        pen.line(places.iter().map(|p| corner(p.second, p.bpm)).chain([end]), 2.0, rgb(color));
        for place in &places {
            let (x, y) = corner(place.second, place.bpm);
            let on = self.is_on(place.point.map_or(Hit::TempoStart, Hit::TempoPoint));
            pen.circle(x, y, 7.5, rgb(if on { WHITE } else { color }));
            pen.tag(&format!("{:.1}", self.mix.bpm_at(place.second)), [x + 11.0, y - 9.0, 18.0], letters(12.0, color).bold(), faint(0, 0.87));
        }
        if self.mix.tempo_points().is_empty() {
            pen.text("Press the line to add a point, drag it to change the tempo, double click to remove it", [90.0, RULER, 26.0], letters(13.0, color));
        }
    }
    fn playhead(&self, pen: &mut Pen) {
        let x = self.head_x;
        if let Some(left) = away(x, self.view.width) {
            let on = self.is_on(Hit::Playhead);
            let time = clock(self.mix.to_clock(self.head));
            let text = if x < 0.0 { format!("◀ {time}") } else { format!("{time} ▶") };
            let look = letters(11.0, WHITE).bold();
            pen.rounded([left, 2.0, AWAY, RULER - 5.0], 2.0, rgb(if on { 0xff6a60 } else { look::PLAYHEAD }));
            pen.text(text.clone(), [left + (AWAY - pen.width(&text, look)) / 2.0, 2.0, RULER - 5.0], look);
            return;
        }
        // Dark on both sides, or it would be lost on the waveforms
        pen.rect([x - 1.5, RULER, 4.0, self.view.height - RULER], faint(0, 0.65));
        pen.rect([x - 0.5, 0.0, 2.0, self.view.height], rgb(look::PLAYHEAD));
        pen.fill_path([(x - 4.5, 0.0), (x + 5.5, 0.0), (x + 0.5, 7.0)], rgb(look::PLAYHEAD));
        if self.mix.tempo_points().iter().any(|p| p.second >= EPS) {
            pen.tag(&format!("{:.1}", self.mix.bpm_at(self.head)), [x + 7.0, 1.0, 17.0], letters(11.0, WHITE).bold(), rgb(look::PLAYHEAD));
        }
    }
}
