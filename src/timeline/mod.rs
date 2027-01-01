//! The mix on two lanes, painted anew at every frame from the model.
mod changes;
mod cuts;
mod hit;
mod keys;
mod kick;
mod loops;
mod menu;
mod mouse;
mod paint;
mod places;
mod tempo;
mod tiles;
mod titles;
mod volume;
mod wave;

pub use changes::short;
pub use hit::{Button, Hit};
pub use loops::{Looping, Tool};
pub use mouse::Hold;
pub use paint::KeyPlace;
pub use tempo::Range;

use crate::planner::{Moved, Planner};
use gpui::{
    canvas, App, Bounds, Context, CursorStyle, DispatchPhase, Entity, Hitbox, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PinchEvent, Pixels, Render, ScrollEvent, Styled, Window,
};
use loops::LoopPart;
use paint::Picture;
use std::cell::RefCell;
use std::rc::Rc;
use tiles::Tiles;

/// Drawn anew only when something on it has changed, or while it plays
pub struct TimelineView(Entity<Planner>, Rc<RefCell<Tiles>>);
impl TimelineView {
    pub fn new(planner: Entity<Planner>, cx: &mut Context<Self>) -> Self {
        cx.observe(&planner, |_, _, cx| cx.notify()).detach();
        cx.subscribe(&planner, |_, _, _: &Moved, cx| cx.notify()).detach();
        Self(planner, Rc::default())
    }
}
impl Render for TimelineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.0.read(cx).sound.is_playing() {
            window.request_animation_frame();
        }
        timeline(self.0.clone(), self.1.clone())
    }
}

/// The element that shows the timeline and takes the mouse on it
fn timeline(planner: Entity<Planner>, tiles: Rc<RefCell<Tiles>>) -> impl IntoElement {
    let shown = planner.clone();
    canvas(
        move |bounds, window, cx| {
            let density = window.scale_factor();
            let picture = shown.update(cx, |p, _| {
                p.view.origin = bounds.origin;
                (p.view.width, p.view.height) = (f64::from(bounds.size.width), f64::from(bounds.size.height));
                p.follow_playhead();
                p.fit_range();
                p.look_under_pointer();
                Picture::of(p, f64::from(density), tiles)
            });
            (picture, window.insert_hitbox(bounds, HitboxBehavior::Normal))
        },
        move |bounds, (picture, hitbox), window, cx| {
            window.set_cursor_style(planner.read(cx).cursor(), &hitbox);
            let keys = picture.paint(bounds, window, cx);
            planner.update(cx, |p, _| p.key_places = keys);
            take_mouse(&planner, bounds, &hitbox, window);
        },
    )
    .size_full()
}

fn take_mouse(planner: &Entity<Planner>, bounds: Bounds<Pixels>, hitbox: &Hitbox, window: &mut Window) {
    let place = move |position: gpui::Point<Pixels>| {
        let at = position - bounds.origin;
        (f64::from(at.x), f64::from(at.y))
    };
    let (p, over) = (planner.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window: &mut Window, cx: &mut App| {
        if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && over.is_hovered(window) {
            p.update(cx, |p, cx| p.mouse_down(place(e.position), e.modifiers.shift, cx));
        }
    });
    let (p, over) = (planner.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &MouseDownEvent, phase, window: &mut Window, cx: &mut App| {
        if phase == DispatchPhase::Bubble && e.button == MouseButton::Right && over.is_hovered(window) {
            p.update(cx, |p, cx| p.right_press(place(e.position), e.position, cx));
        }
    });
    let (p, over) = (planner.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            let over = over.is_hovered(window);
            p.update(cx, |p, cx| p.mouse_moved(place(e.position), over, e.modifiers.shift, cx));
        }
    });
    let p = planner.clone();
    window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble && e.button == MouseButton::Left {
            p.update(cx, |p, cx| p.mouse_up(place(e.position), e.click_count % 2 == 0 && e.click_count > 0, cx));
        }
    });
    let (p, over) = (planner.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &ScrollEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.is_hovered(window) {
            let delta = e.delta.pixel_delta(window.line_height());
            let zooms = e.modifiers.platform || e.modifiers.control;
            p.update(cx, |p, cx| p.wheel(place(e.position).0, (f64::from(delta.x), f64::from(delta.y)), zooms, cx));
        }
    });
    let (p, over) = (planner.clone(), hitbox.clone());
    window.on_mouse_event(move |e: &PinchEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble && over.is_hovered(window) {
            p.update(cx, |p, cx| p.pinch(place(e.position).0, f64::from(e.delta), cx));
        }
    });
}

impl Planner {
    fn cursor(&self) -> CursorStyle {
        let held = self.hold.as_ref().filter(|h| h.is_dragging());
        match held.map_or(self.hover, Hold::hit) {
            Hit::Edge(..) | Hit::Swap(_) | Hit::Loop(_, _, LoopPart::Beats | LoopPart::Times) => CursorStyle::ResizeLeftRight,
            Hit::Loop(_, _, LoopPart::Strip) if held.is_some() => CursorStyle::ClosedHand,
            Hit::Loop(_, _, LoopPart::Strip) => CursorStyle::OpenHand,
            Hit::KeyTurn(..) if held.is_some() => CursorStyle::ClosedHand,
            Hit::KeyTurn(..) => CursorStyle::OpenHand,
            Hit::Level(..) | Hit::KeyLine(..) | Hit::Volume(_) | Hit::TempoStart => CursorStyle::ResizeUpDown,
            Hit::Clip(_) | Hit::TempoPoint(_) if held.is_some() => CursorStyle::ClosedHand,
            Hit::TempoPoint(_) => CursorStyle::OpenHand,
            Hit::Clip(j) if j > 0 => CursorStyle::OpenHand,
            Hit::Button(..) | Hit::Tempo(_) | Hit::Playhead | Hit::Cut(..) | Hit::Loop(..) | Hit::Overlap(_) => CursorStyle::PointingHand,
            Hit::Ruler => CursorStyle::IBeam,
            Hit::Bars(_) => CursorStyle::Crosshair,
            Hit::TempoLine => CursorStyle::DragCopy,
            Hit::Clip(_) | Hit::Nothing => CursorStyle::Arrow,
        }
    }
}
