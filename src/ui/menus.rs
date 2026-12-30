//! The menus that open over the window. One at a time: `Planner::menu`.
use super::look;
use crate::planner::{Menu, Planner};
use gpui::prelude::*;
use gpui::{anchored, deferred, div, px, rgb, AnyElement, Context, Div, MouseButton, Pixels, Point, SharedString};

type Act = Box<dyn Fn(&mut Planner, &mut Context<Planner>)>;
pub struct Item {
    pub label: SharedString,
    /// On the right: a number, a key that does the same, or a mark
    pub note: SharedString,
    pub on: bool,
    pub danger: bool,
    /// A colour of its own
    pub tone: Option<u32>,
    /// A line above it
    pub apart: bool,
    pub act: Act,
}
impl Item {
    pub fn new(label: impl Into<SharedString>, act: impl Fn(&mut Planner, &mut Context<Planner>) + 'static) -> Self {
        Self { label: label.into(), note: SharedString::default(), on: false, danger: false, tone: None, apart: false, act: Box::new(act) }
    }
    pub fn note(self, note: impl Into<SharedString>) -> Self {
        Self { note: note.into(), ..self }
    }
    pub fn on(self, on: bool) -> Self {
        Self { on, ..self }
    }
    /// Something that is on or off
    pub fn check(self, on: bool) -> Self {
        Self { note: if on { "✓" } else { "" }.into(), on, ..self }
    }
    pub fn danger(self, danger: bool) -> Self {
        Self { danger, ..self }
    }
    pub fn tone(self, tone: Option<u32>) -> Self {
        Self { tone, ..self }
    }
    pub fn apart(self, apart: bool) -> Self {
        Self { apart, ..self }
    }
}

pub struct Look {
    pub width: f32,
    /// A choice does not close it
    pub stays: bool,
    /// In the window; none: where the element is put
    pub at: Option<Point<Pixels>>,
}
/// The items as an open menu
pub fn menu(items: Vec<Item>, Look { width, stays, at }: Look, cx: &mut Context<Planner>) -> AnyElement {
    let row = |(i, item): (usize, Item)| {
        let Item { label, note, on, danger, tone, apart, act } = item;
        let color = match (danger, on) {
            (true, _) => look::BAD,
            (_, true) => look::LIT,
            _ => tone.unwrap_or(look::TEXT),
        };
        let line = div()
            .id(("item", i))
            .debug_selector(|| format!("item {label}"))
            .flex()
            .justify_between()
            .gap(px(24.0))
            .px(px(10.0))
            .py(px(6.0))
            .rounded(px(2.0))
            .cursor_pointer()
            .text_color(rgb(color))
            .hover(|s| s.bg(rgb(0x2e2e2e)))
            .on_click(cx.listener(move |me, _, _, cx| {
                if !stays {
                    me.close_menu(cx);
                }
                act(me, cx);
            }))
            .child(label)
            .child(div().text_color(rgb(look::DIM)).text_size(px(12.0)).child(note));
        div().when(apart, |d| d.mt(px(4.0)).pt(px(4.0)).border_t_1().border_color(rgb(0x333333))).child(line)
    };
    let list = div()
        .id("menu")
        .min_w(px(width))
        .max_h(px(480.0))
        .overflow_y_scroll()
        .p(px(4.0))
        .bg(rgb(0x1d1d1d))
        .border_1()
        .border_color(rgb(0x444444))
        .rounded(px(2.0))
        .shadow_lg()
        .occlude()
        .text_size(px(13.0))
        .whitespace_nowrap()
        .children(items.into_iter().enumerate().map(row).collect::<Vec<_>>());
    let place = anchored().snap_to_window_with_margin(px(8.0)).when_some(at, gpui::Anchored::position);
    deferred(place.child(list)).with_priority(1).into_any_element()
}
/// A menu under the button that opens it
pub fn under(button: impl IntoElement, menu: Option<AnyElement>) -> Div {
    div().relative().child(button).children(menu.map(|m| div().absolute().top(px(29.0)).left_0().child(m)))
}

/// While a menu is open: a press anywhere else only closes it
pub fn curtain(open: Option<&Menu>, cx: &mut Context<Planner>) -> Option<AnyElement> {
    open?;
    let close = |button| (button, cx.listener(|me: &mut Planner, _: &gpui::MouseDownEvent, _, cx| me.close_menu(cx)));
    let [(left, on_left), (right, on_right)] = [close(MouseButton::Left), close(MouseButton::Right)];
    Some(deferred(div().absolute().inset_0().occlude().on_mouse_down(left, on_left).on_mouse_down(right, on_right)).into_any_element())
}
