//! Covers and whole tracks at a glance for the rows on the screen, loaded as they come into view.
use super::Planner;
use crate::backend::{Backend, Bands};
use gpui::{App, Context, RenderImage};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Pixels of a cover's side
const COVER: u32 = 88;
/// Covers kept; the ones seen longest ago go first
const COVERS: usize = 400;
/// Pictures of waves kept
const WAVES: usize = 120;
/// Low, mid, high: colour and share of the height, as on the timeline
const WAVE: [(u32, f64); 3] = [(0x2f6bff, 0.98), (0xff9a1f, 0.68), (0xf4f4f4, 0.4)];
/// Rows loaded at once
const AT_ONCE: usize = 6;

#[derive(Default)]
pub struct Rows {
    covers: HashMap<String, (u64, Option<Arc<RenderImage>>)>,
    overviews: HashMap<String, Arc<Bands>>,
    /// The overviews drawn at a size, for drawing them anew at every step takes too long
    waves: HashMap<String, ([u32; 2], Arc<RenderImage>)>,
    /// Files of the rows on the screen
    wanted: Vec<String>,
    /// The one under the mouse: its overview is made first
    pub hovered: Option<String>,
    loading: HashSet<String>,
    /// Their overview was not made yet
    missing: HashSet<String>,
    failed: HashSet<String>,
    making: bool,
    time: u64,
}

impl Rows {
    pub fn cover(&self, file: &str) -> Option<Arc<RenderImage>> {
        self.covers.get(file)?.1.clone()
    }
    pub fn overview(&self, file: &str) -> Option<Arc<Bands>> {
        self.overviews.get(file).cloned()
    }
    /// A whole track; the blue shows where the bass and the drops are. `size`: in pixels of the screen
    pub fn wave(&mut self, file: &str, bands: &Bands, size: [u32; 2], cx: &mut App) -> Arc<RenderImage> {
        if let Some((_, picture)) = self.waves.get(file).filter(|w| w.0 == size) {
            return picture.clone();
        }
        if self.waves.len() >= WAVES {
            self.waves.drain().for_each(|(_, (_, old))| cx.drop_image(old, None));
        }
        let picture = Arc::new(RenderImage::new(vec![image::Frame::new(whole_track(bands, size))]));
        if let Some((_, old)) = self.waves.insert(file.into(), (size, picture.clone())) {
            cx.drop_image(old, None);
        }
        picture
    }
    /// The files may have changed
    pub(super) fn forget_missing(&mut self) {
        self.missing.clear();
        self.failed.clear();
    }
    fn is_known(&self, file: &str) -> bool {
        self.covers.contains_key(file) && (self.overviews.contains_key(file) || self.missing.contains(file) || self.failed.contains(file))
    }
}

fn whole_track(bands: &Bands, [width, height]: [u32; 2]) -> image::RgbaImage {
    let mut picture = image::RgbaImage::new(width, height);
    let middle = f64::from(height) / 2.0;
    for (band, (color, share)) in bands.iter().zip(WAVE).filter(|(b, _)| !b.is_empty()) {
        // The renderer wants blue first
        let [_, r, g, b] = color.to_be_bytes();
        for x in 0..width {
            let level = f64::from(band[x as usize * band.len() / width as usize]) / 99.0;
            let half = (level.powf(1.3) * share * middle).max(0.5);
            for y in (middle - half).round() as u32..((middle + half).round() as u32).min(height) {
                picture.put_pixel(x, y, image::Rgba([b, g, r, 255]));
            }
        }
    }
    picture
}
fn picture(backend: &Backend, file: &str) -> Option<Arc<RenderImage>> {
    let mut picture = image::load_from_memory(&backend.cover(file)?).ok()?.resize_to_fill(COVER, COVER, image::imageops::FilterType::Triangle).into_rgba8();
    // The renderer wants blue first
    picture.pixels_mut().for_each(|p| p.0.swap(0, 2));
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(picture)])))
}

impl Planner {
    /// The rows on the screen now
    pub fn want_rows(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        self.rows.wanted = files;
        self.load_rows(cx);
    }
    pub(super) fn load_rows(&mut self, cx: &mut Context<Self>) {
        let clips = self.mix.clips.iter().map(|c| &c.track.file);
        let next: Vec<String> = clips.chain(&self.rows.wanted).filter(|f| !self.rows.is_known(f) && !self.rows.loading.contains(*f)).cloned().collect();
        let mut seen = HashSet::new();
        for file in next.into_iter().filter(|f| seen.insert(f.clone())).take(AT_ONCE.saturating_sub(self.rows.loading.len())) {
            self.rows.loading.insert(file.clone());
            self.in_background(
                move |backend| Ok((picture(backend, &file), backend.overview(&file, true), file)),
                cx,
                |me, (cover, overview, file), cx| {
                    me.rows.loading.remove(&file);
                    me.rows.time += 1;
                    me.rows.covers.insert(file.clone(), (me.rows.time, cover));
                    me.take_overview(file, overview);
                    me.drop_old_covers(cx);
                    me.load_rows(cx);
                    cx.notify();
                },
            );
        }
        if self.rows.loading.is_empty() {
            self.make_overview(cx);
        }
    }
    fn take_overview(&mut self, file: String, overview: Result<Option<Bands>, String>) {
        match overview {
            Ok(Some(bands)) => {
                self.rows.missing.remove(&file);
                self.rows.overviews.insert(file, Arc::new(bands));
            }
            Ok(None) => drop(self.rows.missing.insert(file)),
            // A file that cannot be read says so when it is played
            Err(_) => drop(self.rows.failed.insert(file)),
        }
    }
    /// Those that were never made are made one by one: each takes about half a second
    fn make_overview(&mut self, cx: &mut Context<Self>) {
        let rows = &self.rows;
        let mut wanted = rows.hovered.iter().chain(&rows.wanted).filter(|f| rows.missing.contains(*f) && !rows.failed.contains(*f));
        let Some(file) = wanted.next().cloned().filter(|_| !rows.making) else { return };
        self.rows.making = true;
        self.in_background(
            move |backend| Ok((backend.overview(&file, false), file)),
            cx,
            |me, (overview, file), cx| {
                me.rows.making = false;
                me.take_overview(file, overview);
                me.load_rows(cx);
                cx.notify();
            },
        );
    }
    fn drop_old_covers(&mut self, cx: &mut Context<Self>) {
        if self.rows.covers.len() <= COVERS {
            return;
        }
        let clips = self.mix.clips.iter().map(|c| &c.track.file);
        let used: HashSet<&String> = clips.chain(&self.rows.wanted).collect();
        let old = self.rows.covers.iter().filter(|(file, _)| !used.contains(file)).min_by_key(|(_, (time, _))| *time).map(|(file, _)| file.clone());
        if let Some((_, Some(image))) = old.and_then(|file| self.rows.covers.remove(&file)) {
            cx.drop_image(image, None);
        }
    }
}
