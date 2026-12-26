use super::look::{Letters, DIGITS, FONT};
use gpui::{
    fill, font, point, px, quad, rgb, size, transparent_black, App, BorderStyle, Bounds, ContentMask, Edges, FontFeatures, PathBuilder, Pixels, Point,
    RenderImage, Rgba, ShapedLine, SharedString, TextAlign, TextRun, Window,
};
use std::sync::Arc;

/// Paints in pixels from the top left corner of the timeline
pub struct Pen<'a> {
    pub window: &'a mut Window,
    pub cx: &'a mut App,
    pub origin: Point<Pixels>,
}

impl Pen<'_> {
    fn at(&self, x: f64, y: f64) -> Point<Pixels> {
        self.origin + point(px(x as f32), px(y as f32))
    }
    fn bounds(&self, [x, y, w, h]: [f64; 4]) -> Bounds<Pixels> {
        Bounds { origin: self.at(x, y), size: size(px(w.max(0.0) as f32), px(h.max(0.0) as f32)) }
    }
    /// Pixels of the screen in one of ours
    pub fn density(&self) -> f64 {
        f64::from(self.window.scale_factor())
    }
    pub fn rect(&mut self, place: [f64; 4], color: Rgba) {
        let bounds = self.bounds(place);
        self.window.paint_quad(fill(bounds, color));
    }
    pub fn rounded(&mut self, place: [f64; 4], radius: f32, color: Rgba) {
        let bounds = self.bounds(place);
        self.window.paint_quad(fill(bounds, color).corner_radii(px(radius)));
    }
    pub fn frame(&mut self, place: [f64; 4], radius: f32, color: Rgba) {
        let bounds = self.bounds(place);
        self.window.paint_quad(quad(bounds, px(radius), transparent_black(), px(1.0), color, BorderStyle::Solid));
    }
    /// Dashed lines down both sides
    pub fn dashed_sides(&mut self, place: [f64; 4], color: Rgba) {
        let bounds = self.bounds(place);
        let sides = Edges { left: px(1.0), right: px(1.0), ..Edges::default() };
        self.window.paint_quad(quad(bounds, px(0.0), transparent_black(), sides, color, BorderStyle::Dashed));
    }
    pub fn circle(&mut self, x: f64, y: f64, radius: f64, color: Rgba) {
        let outer = self.bounds([x - radius, y - radius, radius * 2.0, radius * 2.0]);
        self.window.paint_quad(quad(outer, px(radius as f32), color, px(2.0), rgb(0x111111), BorderStyle::Solid));
    }
    pub fn image(&mut self, place: [f64; 4], radius: f32, image: &Arc<RenderImage>) {
        let bounds = self.bounds(place);
        // A picture that does not fit into the atlas is just not shown
        let _ = self.window.paint_image(bounds, bounds, px(radius).into(), image.clone(), 0, false);
    }
    pub fn fill_path(&mut self, points: impl IntoIterator<Item = (f64, f64)>, color: Rgba) {
        self.path(PathBuilder::fill(), points, true, color);
    }
    pub fn line(&mut self, points: impl IntoIterator<Item = (f64, f64)>, width: f32, color: Rgba) {
        self.path(PathBuilder::stroke(px(width)), points, false, color);
    }
    fn path(&mut self, mut builder: PathBuilder, points: impl IntoIterator<Item = (f64, f64)>, close: bool, color: Rgba) {
        let mut points = points.into_iter().map(|(x, y)| self.at(x, y));
        let Some(first) = points.next() else { return };
        builder.move_to(first);
        points.for_each(|p| builder.line_to(p));
        if close {
            builder.close();
        }
        if let Ok(path) = builder.build() {
            self.window.paint_path(path, color);
        }
    }

    fn shape(&self, text: impl Into<SharedString>, letters: Letters) -> ShapedLine {
        let text = text.into();
        let mut font = font(if letters.mono { DIGITS } else { FONT });
        font.weight = letters.weight;
        // Digits of one width, so that numbers do not tremble
        font.features = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let run = TextRun { len: text.len(), font, color: letters.color.into(), background_color: None, underline: None, strikethrough: None };
        self.window.text_system().shape_line(text, px(letters.size), &[run], None)
    }
    pub fn width(&self, text: &str, letters: Letters) -> f64 {
        f64::from(self.shape(text.to_string(), letters).width())
    }
    /// In the middle of a line `height` high; returns its width
    pub fn text(&mut self, text: impl Into<SharedString>, [x, y, height]: [f64; 3], letters: Letters) -> f64 {
        let line = self.shape(text, letters);
        let _ = line.paint(self.at(x, y), px(height as f32), TextAlign::Left, None, self.window, self.cx);
        f64::from(line.width())
    }
    /// Shortened with … to a width
    pub fn short(&mut self, text: &str, room: f64, [x, y, height]: [f64; 3], letters: Letters) -> f64 {
        if room < 6.0 || text.is_empty() {
            return 0.0;
        }
        if self.width(text, letters) <= room {
            return self.text(text.to_string(), [x, y, height], letters);
        }
        let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        let cut = |n: usize| format!("{}…", text[..ends[n]].trim_end());
        let fitting = ends.partition_point(|&end| self.width(&format!("{}…", text[..end].trim_end()), letters) <= room);
        self.text(cut(fitting.saturating_sub(1)), [x, y, height], letters)
    }
    /// Letters on a ground of their own; returns the width
    pub fn tag(&mut self, text: &str, [x, y, height]: [f64; 3], letters: Letters, ground: Rgba) -> f64 {
        let width = self.width(text, letters) + 10.0;
        self.rounded([x, y, width, height], 2.0, ground);
        self.text(text.to_string(), [x + 5.0, y, height], letters);
        width
    }
    /// Shows of what `paint` does only what falls into a place
    pub fn within(&mut self, place: [f64; 4], paint: impl FnOnce(&mut Pen)) {
        let (bounds, origin, cx) = (self.bounds(place), self.origin, &mut *self.cx);
        self.window.with_content_mask(Some(ContentMask { bounds }), |window| paint(&mut Pen { window, cx, origin }));
    }
}
