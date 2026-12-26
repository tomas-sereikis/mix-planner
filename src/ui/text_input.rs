//! A line of text that can be typed in, or an area of lines: cursor, selection, clipboard, and letters composed by the system.
use super::look::{self, faint};
use gpui::prelude::*;
use gpui::{
    actions, canvas, div, fill, point, px, rgb, size, App, Bounds, ClipboardItem, CursorStyle, ElementInputHandler, EntityInputHandler, EventEmitter,
    FocusHandle, Focusable, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, ShapedLine, SharedString, TextAlign, TextRun,
    UTF16Selection, UnderlineStyle, Window, WrappedLine,
};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

actions!(
    text_input,
    [Up, Down, Backspace, Delete, DeleteWord, Left, Right, SelectLeft, SelectRight, Home, End, SelectHome, SelectEnd, SelectAll, Paste, Cut, Copy]
);

pub fn bind_keys(cx: &mut App) {
    let here = Some("TextInput");
    cx.bind_keys([
        KeyBinding::new("up", Up, here),
        KeyBinding::new("down", Down, here),
        KeyBinding::new("backspace", Backspace, here),
        KeyBinding::new("alt-backspace", DeleteWord, here),
        KeyBinding::new("delete", Delete, here),
        KeyBinding::new("left", Left, here),
        KeyBinding::new("right", Right, here),
        KeyBinding::new("shift-left", SelectLeft, here),
        KeyBinding::new("shift-right", SelectRight, here),
        KeyBinding::new("home", Home, here),
        KeyBinding::new("cmd-left", Home, here),
        KeyBinding::new("end", End, here),
        KeyBinding::new("cmd-right", End, here),
        KeyBinding::new("cmd-shift-left", SelectHome, here),
        KeyBinding::new("cmd-shift-right", SelectEnd, here),
        KeyBinding::new("cmd-a", SelectAll, here),
        KeyBinding::new("cmd-v", Paste, here),
        KeyBinding::new("cmd-x", Cut, here),
        KeyBinding::new("cmd-c", Copy, here),
    ]);
}

/// The text was changed by typing
pub struct Typed;

/// From one line of an area to the next
const LINE: Pixels = px(18.0);

/// The text as it was painted last
enum Shape {
    Line(Box<ShapedLine>),
    /// Each with the place of its first letter in the text; long ones go on in the next row
    Area(Vec<(usize, WrappedLine)>),
}
impl Shape {
    /// Where the cursor stands before a letter: the left end of it, and the top of its row
    fn place(&self, index: usize) -> Point<Pixels> {
        match self {
            Self::Line(line) => point(line.x_for_index(index), px(0.0)),
            Self::Area(lines) => {
                let mut top = px(0.0);
                for (start, line) in lines {
                    if index <= start + line.len() {
                        let place = line.position_for_index(index - start, LINE).unwrap_or_default();
                        return point(place.x, top + place.y);
                    }
                    top += line.size(LINE).height;
                }
                point(px(0.0), top)
            }
        }
    }
    fn index(&self, at: Point<Pixels>) -> usize {
        match self {
            Self::Line(line) => line.closest_index_for_x(at.x),
            Self::Area(lines) => {
                let mut top = px(0.0);
                let mut end = 0;
                for (start, line) in lines {
                    let height = line.size(LINE).height;
                    end = start + line.len();
                    if at.y < top + height {
                        let (Ok(i) | Err(i)) = line.closest_index_for_position(point(at.x, (at.y - top).max(px(0.0))), LINE);
                        return start + i.min(line.len());
                    }
                    top += height;
                }
                end
            }
        }
    }
    fn height(&self) -> Pixels {
        match self {
            Self::Line(_) => LINE,
            Self::Area(lines) => lines.iter().fold(px(0.0), |sum, (_, line)| sum + line.size(LINE).height),
        }
    }
}

pub struct TextInput {
    focus: FocusHandle,
    text: String,
    hint: SharedString,
    selected: Range<usize>,
    /// The cursor is at the start of the selection
    reversed: bool,
    /// Letters still being composed
    marked: Option<Range<usize>>,
    shape: Option<Shape>,
    /// Of the text, which may stick out of the field
    bounds: Bounds<Pixels>,
    field: Bounds<Pixels>,
    selecting: bool,
    centered: bool,
    area: bool,
}
impl EventEmitter<Typed> for TextInput {}
impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl TextInput {
    pub fn new(hint: &'static str, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            text: String::new(),
            hint: hint.into(),
            selected: 0..0,
            reversed: false,
            marked: None,
            shape: None,
            bounds: Bounds::default(),
            field: Bounds::default(),
            selecting: false,
            centered: false,
            area: false,
        }
    }
    pub fn centered(self) -> Self {
        Self { centered: true, ..self }
    }
    /// Of several lines, as high as what it is put in
    pub fn area(self) -> Self {
        Self { area: true, ..self }
    }
    pub fn new_line(&mut self, cx: &mut Context<Self>) {
        self.replace(None, "\n", cx);
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn is_at(&self, place: Point<Pixels>) -> bool {
        self.field.contains(&place)
    }
    /// Without telling anybody
    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text != text {
            self.text = text.into();
            self.selected = self.text.len()..self.text.len();
            (self.reversed, self.marked) = (false, None);
            cx.notify();
        }
    }
    /// Takes the keyboard, with everything selected
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.select(0..self.text.len(), false, cx);
    }

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }
    fn select(&mut self, range: Range<usize>, reversed: bool, cx: &mut Context<Self>) {
        (self.selected, self.reversed) = (range, reversed);
        cx.notify();
    }
    fn move_to(&mut self, place: usize, cx: &mut Context<Self>) {
        self.select(place..place, false, cx);
    }
    fn select_to(&mut self, place: usize, cx: &mut Context<Self>) {
        let anchor = if self.reversed { self.selected.end } else { self.selected.start };
        self.select(anchor.min(place)..anchor.max(place), place < anchor, cx);
    }
    fn before(&self, place: usize) -> usize {
        self.text.grapheme_indices(true).rev().find(|(i, _)| *i < place).map_or(0, |(i, _)| i)
    }
    fn after(&self, place: usize) -> usize {
        self.text.grapheme_indices(true).find(|(i, _)| *i > place).map_or(self.text.len(), |(i, _)| i)
    }
    fn word_before(&self, place: usize) -> usize {
        self.text.unicode_word_indices().rev().find(|(i, _)| *i < place).map_or(0, |(i, _)| i)
    }
    /// Puts a text in place of a part of it, or of what is selected
    fn replace(&mut self, range: Option<Range<usize>>, text: &str, cx: &mut Context<Self>) {
        let range = range.or(self.marked.take()).unwrap_or(self.selected.clone());
        self.text.replace_range(range.clone(), text);
        self.marked = None;
        self.move_to(range.start + text.len(), cx);
        cx.emit(Typed);
    }
    fn delete_to(&mut self, place: usize, cx: &mut Context<Self>) {
        let at = self.cursor();
        let range = if self.selected.is_empty() { at.min(place)..at.max(place) } else { self.selected.clone() };
        self.replace(Some(range), "", cx);
    }
    fn copy(&self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() {
            cx.write_to_clipboard(ClipboardItem::new_string(self.text[self.selected.clone()].into()));
        }
    }

    fn place_at(&self, position: Point<Pixels>) -> usize {
        self.shape.as_ref().filter(|_| !self.text.is_empty()).map_or(0, |shape| shape.index(position - self.bounds.origin))
    }
    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let was_typing = self.focus.is_focused(window);
        self.focus.focus(window, cx);
        cx.stop_propagation();
        if !was_typing || event.click_count > 1 {
            return self.select(0..self.text.len(), false, cx);
        }
        self.selecting = true;
        let place = self.place_at(event.position);
        if event.modifiers.shift {
            self.select_to(place, cx);
        } else {
            self.move_to(place, cx);
        }
    }
    fn dragged(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.selecting &= event.dragging();
        if self.selecting {
            self.select_to(self.place_at(event.position), cx);
        }
    }

    fn place_of_utf16(&self, place: usize) -> usize {
        let mut left = place;
        for (i, c) in self.text.char_indices() {
            if left == 0 {
                return i;
            }
            left = left.saturating_sub(c.len_utf16());
        }
        self.text.len()
    }
    fn to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let count = |place: usize| self.text[..place].encode_utf16().count();
        count(range.start)..count(range.end)
    }
    fn range_from(&self, range: &Range<usize>) -> Range<usize> {
        self.place_of_utf16(range.start)..self.place_of_utf16(range.end)
    }
}

/// How the system types into it
impl EntityInputHandler for TextInput {
    fn text_for_range(&mut self, range: Range<usize>, actual: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        let range = self.range_from(&range);
        *actual = Some(self.to_utf16(&range));
        Some(self.text[range].into())
    }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection { range: self.to_utf16(&self.selected), reversed: self.reversed })
    }
    fn set_selected_text_range(&mut self, range: Range<usize>, _: &mut Window, cx: &mut Context<Self>) {
        self.select(self.range_from(&range), false, cx);
    }
    fn text_length_utf16(&mut self, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.text.encode_utf16().count())
    }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| self.to_utf16(r))
    }
    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }
    fn replace_text_in_range(&mut self, range: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.replace(range.map(|r| self.range_from(&r)), text, cx);
    }
    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|r| self.range_from(&r)).or(self.marked.clone()).unwrap_or(self.selected.clone());
        let start = range.start;
        self.replace(Some(range), text, cx);
        self.marked = (!text.is_empty()).then(|| start..start + text.len());
        if let Some(selected) = selected {
            let before = self.text[..start].encode_utf16().count();
            self.select(self.range_from(&(before + selected.start..before + selected.end)), false, cx);
        }
    }
    fn bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let (range, shape) = (self.range_from(&range), self.shape.as_ref()?);
        let [from, to] = [range.start, range.end].map(|i| self.bounds.origin + shape.place(i));
        let bottom = if self.area { to.y + LINE } else { bounds.bottom() };
        Some(Bounds::from_corners(from, point(to.x, bottom)))
    }
    fn selection_bounds_for_range(&mut self, range: Range<usize>, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) -> Vec<Bounds<Pixels>> {
        self.bounds_for_range(range, bounds, window, cx).into_iter().collect()
    }
    fn character_index_for_point(&mut self, point: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        Some(self.to_utf16(&(0..self.place_at(point))).end)
    }
}

impl TextInput {
    fn paint(&mut self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let style = window.text_style();
        let empty = self.text.is_empty();
        let shown: SharedString = if empty { self.hint.clone() } else { self.text.clone().into() };
        let color = if empty { rgb(0x666666).into() } else { style.color };
        let run = |len: usize, underlined: bool| TextRun {
            len,
            font: style.font(),
            color,
            background_color: None,
            underline: underlined.then(|| UnderlineStyle { color: Some(color), thickness: px(1.0), wavy: false }),
            strikethrough: None,
        };
        let marked = self.marked.clone().unwrap_or(0..0);
        let runs = [run(marked.start, false), run(marked.len(), true), run(shown.len() - marked.end, false)];
        let runs: Vec<TextRun> = runs.into_iter().filter(|r| r.len > 0).collect();
        let font = style.font_size.to_pixels(window.rem_size());
        if self.area {
            return self.paint_area(bounds, shown, font, &runs, window, cx);
        }
        let line = window.text_system().shape_line(shown, font, &runs, None);

        let typing = self.focus.is_focused(window) && window.is_window_active();
        // Long texts are held so that the cursor can be seen
        let cursor = if empty || !typing { px(0.0) } else { line.x_for_index(self.cursor()) };
        let shift = if self.centered { (bounds.size.width - line.width()).max(px(0.0)) / 2.0 } else { (bounds.size.width - px(2.0) - cursor).min(px(0.0)) };
        let left = bounds.left() + shift;
        let part = |from: Pixels, to: Pixels| Bounds { origin: point(left + from, bounds.top()), size: size(to - from, bounds.size.height) };
        if typing && !self.selected.is_empty() {
            window.paint_quad(fill(part(line.x_for_index(self.selected.start), line.x_for_index(self.selected.end)), faint(look::DECK_A, 0.35)));
        }
        let _ = line.paint(point(left, bounds.top()), bounds.size.height, TextAlign::Left, None, window, cx);
        if typing && self.selected.is_empty() {
            window.paint_quad(fill(part(cursor, cursor + px(1.5)), rgb(0xffffff)));
        }
        self.field = bounds;
        self.bounds = Bounds { origin: point(left, bounds.top()), size: bounds.size };
        self.shape = Some(Shape::Line(Box::new(line)));
    }
    fn paint_area(&mut self, bounds: Bounds<Pixels>, shown: SharedString, font: Pixels, runs: &[TextRun], window: &mut Window, cx: &mut Context<Self>) {
        let lines = window.text_system().shape_text(shown, font, runs, Some(bounds.size.width - px(2.0)), None).unwrap_or_default();
        let mut start = 0;
        let lines = lines.into_iter().map(|line| {
            let at = start;
            start += line.len() + 1;
            (at, line)
        });
        let shape = Shape::Area(lines.collect());
        let place = |i: usize| if self.text.is_empty() { Point::default() } else { shape.place(i) };
        let typing = self.focus.is_focused(window) && window.is_window_active();
        let cursor = place(self.cursor());
        // Scrolled so that the cursor can be seen
        let lowest = (shape.height() - bounds.size.height).max(px(0.0));
        let scroll = (cursor.y + LINE - bounds.size.height).max(px(0.0)).min(lowest);
        let origin = point(bounds.left(), bounds.top() - scroll);
        if typing && !self.selected.is_empty() {
            let (from, to) = (place(self.selected.start), place(self.selected.end));
            let mut top = from.y;
            while top <= to.y {
                let left = if top == from.y { from.x } else { px(0.0) };
                let right = if top == to.y { to.x } else { bounds.size.width };
                window.paint_quad(fill(Bounds { origin: origin + point(left, top), size: size(right - left, LINE) }, faint(look::DECK_A, 0.35)));
                top += LINE;
            }
        }
        if let Shape::Area(lines) = &shape {
            let mut top = origin.y;
            for (_, line) in lines {
                let _ = line.paint(point(origin.x, top), LINE, TextAlign::Left, None, window, cx);
                top += line.size(LINE).height;
            }
        }
        if typing && self.selected.is_empty() {
            window.paint_quad(fill(Bounds { origin: origin + cursor, size: size(px(1.5), LINE) }, rgb(0xffffff)));
        }
        (self.field, self.bounds, self.shape) = (bounds, Bounds { origin, size: bounds.size }, Some(shape));
    }
    /// To the row above or below; in a field of one line these keys are for others
    fn step(&mut self, rows: f32, cx: &mut Context<Self>) {
        match &self.shape {
            Some(shape) if self.area => {
                let at = shape.place(self.cursor()) + point(px(0.0), LINE * (rows + 0.5));
                self.move_to(if at.y < px(0.0) { 0 } else { shape.index(at) }, cx);
            }
            _ => cx.propagate(),
        }
    }
}

impl Render for TextInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let paint = move |bounds: Bounds<Pixels>, (): (), window: &mut Window, cx: &mut App| {
            let focus = me.read(cx).focus.clone();
            window.handle_input(&focus, ElementInputHandler::new(bounds, me.clone()), cx);
            window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| me.update(cx, |me, cx| me.paint(bounds, window, cx)));
        };
        div()
            .size_full()
            .flex()
            .items_center()
            .key_context("TextInput")
            .track_focus(&self.focus)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|me, _: &Up, _, cx| me.step(-1.0, cx)))
            .on_action(cx.listener(|me, _: &Down, _, cx| me.step(1.0, cx)))
            .on_action(cx.listener(|me, _: &Backspace, _, cx| me.delete_to(me.before(me.cursor()), cx)))
            .on_action(cx.listener(|me, _: &DeleteWord, _, cx| me.delete_to(me.word_before(me.cursor()), cx)))
            .on_action(cx.listener(|me, _: &Delete, _, cx| me.delete_to(me.after(me.cursor()), cx)))
            .on_action(cx.listener(|me, _: &Left, _, cx| me.move_to(if me.selected.is_empty() { me.before(me.cursor()) } else { me.selected.start }, cx)))
            .on_action(cx.listener(|me, _: &Right, _, cx| me.move_to(if me.selected.is_empty() { me.after(me.cursor()) } else { me.selected.end }, cx)))
            .on_action(cx.listener(|me, _: &SelectLeft, _, cx| me.select_to(me.before(me.cursor()), cx)))
            .on_action(cx.listener(|me, _: &SelectRight, _, cx| me.select_to(me.after(me.cursor()), cx)))
            .on_action(cx.listener(|me, _: &Home, _, cx| me.move_to(0, cx)))
            .on_action(cx.listener(|me, _: &End, _, cx| me.move_to(me.text.len(), cx)))
            .on_action(cx.listener(|me, _: &SelectHome, _, cx| me.select_to(0, cx)))
            .on_action(cx.listener(|me, _: &SelectEnd, _, cx| me.select_to(me.text.len(), cx)))
            .on_action(cx.listener(|me, _: &SelectAll, _, cx| me.select(0..me.text.len(), false, cx)))
            .on_action(cx.listener(|me, _: &Copy, _, cx| me.copy(cx)))
            .on_action(cx.listener(|me, _: &Cut, _, cx| {
                me.copy(cx);
                me.replace(None, "", cx);
            }))
            .on_action(cx.listener(|me, _: &Paste, _, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    let text = if me.area { text } else { text.replace('\n', " ") };
                    me.replace(None, &text, cx);
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_mouse_move(cx.listener(Self::dragged))
            .child(canvas(|_, _, _| (), paint).w_full().map(|c| if self.area { c.h_full() } else { c.h(px(20.0)) }))
    }
}
