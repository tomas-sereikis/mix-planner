use super::look::{self, faint, lighter};
use gpui::prelude::*;
use gpui::{
    div, linear_color_stop, linear_gradient, point, px, rgb, AnyElement, AnyView, App, Background, BoxShadow, Div, FontWeight, SharedString, Stateful, Window,
};

/// Lighter above: the light falls from there
pub fn slope(above: u32, below: u32) -> Background {
    linear_gradient(180.0, linear_color_stop(rgb(above), 0.0), linear_color_stop(rgb(below), 1.0))
}
/// The ground of a panel that stands out of the window
pub fn raised<E: Styled>(element: E) -> E {
    element.bg(slope(0x383838, 0x2c2c2c))
}
/// Light on the upper edge of something raised
pub fn lip() -> Div {
    div().absolute().top_0().left_0().right_0().h(px(1.0)).bg(faint(0xffffff, 0.09))
}
/// Light on the lower edge of something set into a panel
fn sunk() -> Vec<BoxShadow> {
    vec![BoxShadow { color: faint(0xffffff, 0.1).into(), offset: point(px(0.0), px(1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: false }]
}

/// A key set into the panel, alight while it is on; `id` also names it for the tests
pub fn button(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let (id, label) = (id.into(), label.into());
    div()
        .id(id.clone())
        .debug_selector(|| id.to_string())
        .h(px(26.0))
        .px(px(10.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(px(5.0))
        .rounded(px(2.0))
        .border_1()
        .border_color(rgb(0x121212))
        .shadow(sunk())
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.opacity(0.82))
        .active(|s| s.opacity(0.6))
        .map(|b| if on { filled(b, look::LIT) } else { b.bg(slope(0x2a2a2a, 0x1d1d1d)).text_color(rgb(look::QUIET)) })
        .when(!label.is_empty(), |b| b.child(label))
}
/// A button that is on, in a colour of its own: it shines on what is around it
pub fn filled(button: Stateful<Div>, color: u32) -> Stateful<Div> {
    let glow = BoxShadow { color: faint(color, 0.4).into(), offset: point(px(0.0), px(0.0)), blur_radius: px(7.0), spread_radius: px(0.0), inset: false };
    let bright = slope(lighter(color, 0.3), lighter(color, -0.18));
    button.bg(bright).border_color(rgb(lighter(color, -0.35))).shadow(vec![glow]).text_color(rgb(look::ON_LIT))
}

/// Buttons side by side as one
pub fn group(buttons: impl IntoIterator<Item = AnyElement>) -> Div {
    div().flex().flex_none().gap(px(2.0)).children(buttons)
}
pub fn heading(text: impl Into<SharedString>) -> Div {
    div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(look::DIM)).whitespace_nowrap().child(text.into())
}
/// The name of a key on the keyboard
pub fn key_cap(text: &'static str) -> Div {
    div()
        .px(px(4.0))
        .rounded(px(2.0))
        .border_1()
        .border_color(rgb(0x444444))
        .text_size(px(10.5))
        .line_height(px(14.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(0xaaaaaa))
        .child(text)
}

struct Tip(SharedString);
impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let text = div()
            .max_w(px(320.0))
            .px(px(8.0))
            .py(px(5.0))
            .rounded(px(3.0))
            .bg(rgb(0x2e2e2e))
            .border_1()
            .border_color(rgb(0x4a4a4a))
            .text_size(px(12.0))
            .text_color(rgb(0xe0e0e0))
            .child(self.0.clone());
        div().pt(px(4.0)).child(text.shadow_md())
    }
}
/// For `tooltip`: what a thing does
pub fn tip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView {
    let text = text.into();
    move |_, cx| cx.new(|_| Tip(text.clone())).into()
}

/// The ground of a field to type in or to choose from
pub fn field() -> Div {
    div()
        .h(px(26.0))
        .px(px(8.0))
        .flex()
        .items_center()
        .rounded(px(2.0))
        .border_1()
        .border_color(rgb(0x050505))
        .bg(slope(0x090909, 0x131313))
        .shadow(sunk())
        .text_size(px(13.0))
}
/// Dims what cannot be used now
pub fn dimmed(element: Stateful<Div>, off: bool) -> Stateful<Div> {
    element.when(off, |e| e.text_color(faint(look::TEXT, 0.35)))
}
