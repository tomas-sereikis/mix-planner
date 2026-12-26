use crate::backend::Backend;
use crate::look;
use crate::model::Edge;
use crate::planner::Planner;
use crate::timeline::timeline;
use gpui::prelude::*;
use gpui::{div, px, rgb, Context, FocusHandle, KeyDownEvent, Window};
use std::path::PathBuf;
use std::time::Instant;

/// The whole window: the bar and the timeline under it
pub struct Screen {
    planner: gpui::Entity<Planner>,
    focus: FocusHandle,
    frames: Frames,
}

impl Screen {
    pub fn new(backend: Backend, kept: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let planner = cx.new(|cx| Planner::new(backend, kept, cx));
        cx.observe(&planner, |_, _, cx| cx.notify()).detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self { planner, focus, frames: Frames::default() }
    }
    pub fn planner(&self) -> &gpui::Entity<Planner> {
        &self.planner
    }
    fn key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let (stroke, held) = (&event.keystroke, event.is_held);
        let command = stroke.modifiers.platform || stroke.modifiers.control;
        self.planner.update(cx, |p, cx| match (stroke.key.as_str(), command) {
            ("z", true) if stroke.modifiers.shift => p.redo(cx),
            ("z", true) => p.undo(cx),
            ("space", false) if !held => p.toggle(cx),
            ("i", false) if !held => p.cut(Edge::Start, cx),
            ("o", false) if !held => p.cut(Edge::End, cx),
            ("f", false) if !held => p.toggle_follow(cx),
            ("+" | "=", _) => p.zoom(1.8, p.view.width / 2.0, cx),
            ("-", _) => p.zoom(1.0 / 1.8, p.view.width / 2.0, cx),
            _ => cx.propagate(),
        });
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.planner.update(cx, |p, _| {
            p.follow_sound();
            p.sound.is_playing()
        });
        if playing {
            window.request_animation_frame();
        }
        let frame = self.frames.count(playing);
        let title = window.window_title();
        let (bar, menu) = self.planner.update(cx, |p, cx| {
            if !p.file.name.is_empty() && !title.starts_with(&p.file.name) {
                window.set_window_title(&format!("{} — Mix Planner GPUI", p.file.name));
            }
            let open = p.menu_open;
            (p.bar(open, frame, cx), open.then(|| p.menu(cx).into_any_element()))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .bg(rgb(look::BACKGROUND))
            .text_color(rgb(look::TEXT))
            .text_size(px(13.0))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|me, e, _, cx| me.key(e, cx)))
            .child(bar)
            .child(div().flex_1().min_h_0().child(timeline(self.planner.clone())))
            .children(menu)
    }
}

/// Frames a second while playing, told twice a second
struct Frames {
    since: Instant,
    drawn: u32,
    told: Option<String>,
}
impl Default for Frames {
    fn default() -> Self {
        Self { since: Instant::now(), drawn: 0, told: None }
    }
}
impl Frames {
    fn count(&mut self, playing: bool) -> Option<String> {
        self.drawn += 1;
        let passed = self.since.elapsed().as_secs_f64();
        if !playing {
            *self = Self::default();
        } else if passed >= 0.5 {
            *self = Self { told: Some(format!("{:.0} fps", f64::from(self.drawn) / passed)), ..Self::default() };
        }
        self.told.clone()
    }
}
