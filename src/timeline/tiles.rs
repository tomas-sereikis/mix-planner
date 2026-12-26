//! Waveforms as pictures: while only the view runs along, they are moved instead of drawn anew.
use crate::model::Mix;
use gpui::{App, RenderImage, Window};
use std::collections::HashMap;
use std::sync::Arc;

/// Pixels of the screen in a tile
pub const WIDTH: usize = 512;
/// Tiles kept, and how many are made in one frame: more would be felt
const KEPT: usize = 64;
const AT_ONCE: usize = 2;

/// A clip and its wave, and the number of the tile from the start of the mix
pub type Key = (u64, usize, i64);

#[derive(Default)]
pub struct Tiles {
    mix: Mix,
    /// Pixels a second, density and size of the lanes
    look: [f64; 3],
    pictures: HashMap<Key, (u64, Arc<RenderImage>)>,
    frame: u64,
    /// The last frame was drawn in the same way
    steady: bool,
    made: usize,
}
impl Tiles {
    /// Before a frame. While the mix is changed or zoomed no pictures are made
    pub fn begin(&mut self, mix: &Mix, look: [f64; 3], window: &mut Window, cx: &mut App) {
        self.frame += 1;
        self.made = 0;
        self.steady = self.look == look && self.mix == *mix;
        if !self.steady {
            (self.mix, self.look) = (mix.clone(), look);
            self.pictures.drain().for_each(|(_, (_, old))| cx.drop_image(old, Some(window)));
        }
        while self.pictures.len() > KEPT {
            let Some(oldest) = self.pictures.iter().min_by_key(|(_, (seen, _))| *seen).map(|(key, _)| *key) else { return };
            if let Some((_, old)) = self.pictures.remove(&oldest) {
                cx.drop_image(old, Some(window));
            }
        }
    }
    /// None: it is not made now
    pub fn get(&mut self, key: Key, make: impl FnOnce() -> image::RgbaImage) -> Option<Arc<RenderImage>> {
        if !self.steady {
            return None;
        }
        if let Some((seen, picture)) = self.pictures.get_mut(&key) {
            *seen = self.frame;
            return Some(picture.clone());
        }
        if self.made == AT_ONCE {
            return None;
        }
        self.made += 1;
        let picture = Arc::new(RenderImage::new(vec![image::Frame::new(make())]));
        self.pictures.insert(key, (self.frame, picture.clone()));
        Some(picture)
    }
}

/// A white line down a picture
pub fn line(picture: &mut image::RgbaImage, x: f64, alpha: f64) {
    if !(0.0..f64::from(picture.width())).contains(&x) {
        return;
    }
    for y in 0..picture.height() {
        over(&mut picture.get_pixel_mut(x as u32, y).0, [255.0; 3], alpha);
    }
}
/// A colour laid over a pixel, blue first as the renderer wants it
fn over(pixel: &mut [u8; 4], color: [f64; 3], share: f64) {
    let under = f64::from(pixel[3]) / 255.0 * (1.0 - share);
    let alpha = share + under;
    for (channel, new) in pixel.iter_mut().zip(color) {
        *channel = if alpha > 0.0 { ((new * share + f64::from(*channel) * under) / alpha).round() as u8 } else { 0 };
    }
    pixel[3] = (alpha * 255.0).round() as u8;
}

/// Bands over each other around a middle. `heights`: half of the height of every column, for each band with its colour
pub fn paint(size: [usize; 2], middle: f64, bands: &[(u32, Vec<f64>)]) -> image::RgbaImage {
    let [width, height] = size;
    let mut picture = image::RgbaImage::new(width as u32, height as u32);
    for (color, heights) in bands {
        let [_, r, g, b] = color.to_be_bytes().map(f64::from);
        for x in 0..width {
            // The edge goes straight from one height to the next: how much of a column is further from the middle than `d`
            let (low, high) = (heights[x].min(heights[x + 1]), heights[x].max(heights[x + 1]));
            let beyond = |d: f64| {
                if d <= low {
                    (low + high) / 2.0 - d
                } else if d < high {
                    (high - d).powi(2) / (high - low) / 2.0
                } else {
                    0.0
                }
            };
            let between = |near: f64, far: f64| beyond(near.max(0.0)) - beyond(far.max(0.0));
            for y in (middle - high).max(0.0) as usize..((middle + high).ceil() as usize).min(height) {
                let (above, below) = (y as f64 - middle, y as f64 + 1.0 - middle);
                let share = (between(above, below) + between(-below, -above)).clamp(0.0, 1.0);
                over(&mut picture.get_pixel_mut(x as u32, y as u32).0, [b, g, r], share);
            }
        }
    }
    picture
}
