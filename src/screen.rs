//! The whole window: the bar, the timeline, the list under it, and the keys that work anywhere.
use crate::app_menu::{AutoExport, ExportFolder, ExportNow};
use crate::backend::Backend;
use crate::bar::{Bar, ZOOM_STEP};
use crate::list::ListView;
use crate::model::Edge;
use crate::planner::{Menu, Moved, Planner};
use crate::timeline::TimelineView;
use crate::timeline::Tool;
use crate::ui::controls::raised;
use crate::ui::letter::{Answer, Letter};
use crate::ui::look;
use crate::ui::menus::curtain;
use crate::ui::text_input::{TextInput, Typed};
use gpui::prelude::*;
use gpui::{
    canvas, deferred, div, img, px, rgb, AnyElement, Context, CursorStyle, DispatchPhase, Entity, FocusHandle, Focusable, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, StyleRefinement, Window,
};
use std::path::PathBuf;

const SPLIT: f32 = 7.0;
/// The timeline is no lower than this, and leaves the list so much
const LOWEST: f64 = 150.0;
const LIST: f64 = 220.0;

pub struct Screen {
    planner: Entity<Planner>,
    timeline: Entity<TimelineView>,
    list: Entity<ListView>,
    search: Entity<TextInput>,
    name: Entity<TextInput>,
    tempo: Entity<TextInput>,
    tag: Entity<TextInput>,
    /// Something for the maker is being written: nothing else can be done meanwhile
    letter: Option<Entity<Letter>>,
    focus: FocusHandle,
    /// The line under the timeline is held: height of the timeline and place of the mouse when it was taken
    split: Option<(f64, f64)>,
}
/// Which field is typed in
#[derive(Clone, Copy, PartialEq, Eq)]
enum Typing {
    Nowhere,
    Search,
    Name,
    Tempo,
    Tag,
}

impl Screen {
    pub fn new(planner: Entity<Planner>, data: PathBuf, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| TextInput::new("Search", cx));
        let name = cx.new(|cx| TextInput::new("Name this mix", cx));
        let tempo = cx.new(|cx| TextInput::new("", cx).centered());
        let tag = cx.new(|cx| TextInput::new("New tag, e.g. Energy", cx));
        let timeline = cx.new(|cx| TimelineView::new(planner.clone(), cx));
        let list = cx.new(|cx| ListView::new(planner.clone(), search.clone(), cx));
        cx.subscribe(&planner, |_, _, _: &Moved, cx| cx.notify()).detach();
        cx.observe_in(&planner, window, |me, _, window, cx| me.planner_changed(window, cx)).detach();
        cx.subscribe(&search, |me, search, _: &Typed, cx| {
            let text = search.read(cx).text().to_string();
            me.planner.update(cx, |p, cx| p.set_text(&text, cx));
        })
        .detach();
        cx.observe_window_activation(window, |me, window, cx| {
            if !window.is_window_active() {
                me.planner.update(cx, |p, cx| {
                    p.flush();
                    p.export_before_leaving(cx);
                });
            }
        })
        .detach();
        cx.observe_window_bounds(window, |me, window, cx| {
            if window.is_fullscreen() {
                return;
            }
            // The place is that of the whole window, the size without the title bar: so it is opened again
            let (origin, size) = (window.bounds().origin, window.viewport_size());
            let place = [origin.x, origin.y, size.width, size.height].map(f32::from);
            me.planner.update(cx, |p, _| p.window_moved(place));
        })
        .detach();
        cx.on_app_quit(|me, cx| {
            me.planner.update(cx, |p, _| {
                p.flush();
                p.keep_view();
            });
            async {}
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let crash = Letter::of_crash(data, window, cx);
        let mut screen = Self { planner, timeline, list, search, name, tempo, tag, letter: None, focus, split: None };
        if let Some(letter) = crash {
            screen.show(letter, window, cx);
        }
        screen
    }
    pub fn open(backend: Backend, window: &mut Window, cx: &mut gpui::App) -> Entity<Self> {
        let data = backend.data().to_path_buf();
        let planner = cx.new(|cx| Planner::new(backend, cx));
        cx.new(|cx| Self::new(planner, data, window, cx))
    }
    pub fn planner(&self) -> &Entity<Planner> {
        &self.planner
    }

    fn show(&mut self, letter: Entity<Letter>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(&letter, window, |me, _, answer: &Answer, window, cx| {
            if matches!(answer, Answer::Closed) {
                me.letter = None;
            }
            me.focus.focus(window, cx);
            cx.notify();
        })
        .detach();
        self.letter = Some(letter);
        cx.notify();
    }
    /// From the menu at the top of the screen
    fn unless_writing(&self, cx: &mut Context<Self>, act: impl FnOnce(&mut Planner, &mut Context<Planner>)) {
        if self.letter.is_none() {
            self.planner.update(cx, act);
        }
    }
    fn typing(&self, window: &Window, cx: &gpui::App) -> Typing {
        let fields = [(&self.search, Typing::Search), (&self.name, Typing::Name), (&self.tempo, Typing::Tempo), (&self.tag, Typing::Tag)];
        fields.into_iter().find(|(field, _)| field.focus_handle(cx).is_focused(window)).map_or(Typing::Nowhere, |f| f.1)
    }
    fn planner_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typing = self.typing(window, cx);
        let (name, tempo, text, wants_name, wants_tag) = self.planner.update(cx, |p, _| {
            let name = if p.papers.is_untitled() { String::new() } else { p.papers.name().to_string() };
            let tempo = if p.mix.clips.is_empty() && p.mix.tempo.is_none() { String::new() } else { format!("{:.1}", p.mix.bpm()) };
            (name, tempo, p.list.filters.text.clone(), std::mem::take(&mut p.wants_name), std::mem::take(&mut p.wants_tag))
        });
        self.search.update(cx, |i, cx| i.set_text(&text, cx));
        if typing != Typing::Name {
            self.name.update(cx, |i, cx| i.set_text(&name, cx));
        }
        if typing != Typing::Tempo {
            self.tempo.update(cx, |i, cx| i.set_text(&tempo, cx));
        }
        if wants_tag {
            self.tag.update(cx, |i, cx| {
                i.set_text("", cx);
                i.start(window, cx);
            });
        }
        if self.planner.update(cx, |p, _| std::mem::take(&mut p.wants_letter)) {
            let letter = Letter::feedback(window, cx);
            self.show(letter, window, cx);
        }
        if wants_name {
            self.name.update(cx, |i, cx| i.start(window, cx));
        }
        cx.notify();
    }
    /// The keys go back to the whole window. What was typed counts also when the user just goes on elsewhere
    fn leave_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.typing(window, cx) {
            Typing::Name => self.take_name(cx),
            Typing::Tempo => self.take_tempo(cx),
            _ => (),
        }
        self.focus.focus(window, cx);
    }
    /// Before whatever is pressed does its own
    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let field = match self.typing(window, cx) {
            Typing::Nowhere => return,
            Typing::Search => &self.search,
            Typing::Name => &self.name,
            Typing::Tempo => &self.tempo,
            Typing::Tag => &self.tag,
        };
        if !field.read(cx).is_at(event.position) {
            self.leave_fields(window, cx);
        }
    }
    fn take_name(&mut self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().to_string();
        self.planner.update(cx, |p, cx| {
            if name.trim() != if p.papers.is_untitled() { "" } else { p.papers.name() } {
                p.rename(&name, cx);
            }
        });
    }
    /// The panel stays open for another one
    fn take_tag(&mut self, cx: &mut Context<Self>) {
        let tag = self.tag.read(cx).text().to_string();
        self.planner.update(cx, |p, cx| {
            if let Some(Menu::Tags(path, _)) = p.menu.clone() {
                p.tag_folder(&path, &tag, true, cx);
            }
        });
        self.tag.update(cx, |i, cx| i.set_text("", cx));
    }
    /// Anything out of range returns to the tempo of the first track
    fn take_tempo(&mut self, cx: &mut Context<Self>) {
        let bpm = self.tempo.read(cx).text().trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
        self.planner.update(cx, |p, cx| {
            if (bpm - p.mix.bpm()).abs() >= 0.05 {
                p.set_tempo(bpm, cx);
            }
        });
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let stroke = &event.keystroke;
        if let Some(letter) = self.letter.clone() {
            if letter.update(cx, |l, cx| l.key(&stroke.key, stroke.modifiers.platform, window, cx)) {
                cx.stop_propagation();
            }
            return;
        }
        let (key, typing) = (stroke.key.as_str(), self.typing(window, cx));
        let command = stroke.modifiers.platform || stroke.modifiers.control;
        let done = if key == "escape" {
            self.escape(typing, window, cx);
            true
        } else if command {
            self.command(key, stroke.modifiers.shift, typing, window, cx)
        } else if stroke.modifiers.alt {
            false
        } else if typing == Typing::Tag {
            if key == "enter" {
                self.take_tag(cx);
            }
            key == "enter"
        } else if matches!(typing, Typing::Name | Typing::Tempo) {
            // Leaving the field takes what is in it
            if key == "enter" {
                self.leave_fields(window, cx);
            }
            key == "enter"
        } else {
            self.plain(key, typing == Typing::Search, event.is_held, cx)
        };
        if done {
            cx.stop_propagation();
        }
    }
    fn escape(&mut self, typing: Typing, window: &mut Window, cx: &mut Context<Self>) {
        self.planner.update(cx, |p, cx| {
            p.close_menu(cx);
            p.drop_carried(cx);
            p.stop_looping(cx);
            if typing == Typing::Search {
                p.set_text("", cx);
            }
        });
        // What was typed is given up
        let (name, tempo) =
            self.planner.read_with(cx, |p, _| (if p.papers.is_untitled() { String::new() } else { p.papers.name().into() }, format!("{:.1}", p.mix.bpm())));
        match typing {
            Typing::Name => self.name.update(cx, |i, cx| i.set_text(&name, cx)),
            Typing::Tempo => self.tempo.update(cx, |i, cx| i.set_text(&tempo, cx)),
            _ => (),
        }
        self.focus.focus(window, cx);
    }
    fn command(&mut self, key: &str, shift: bool, typing: Typing, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key {
            "f" => self.search.update(cx, |i, cx| i.start(window, cx)),
            "s" => {
                self.leave_fields(window, cx);
                self.planner.update(cx, Planner::save_wanted);
            }
            "z" if matches!(typing, Typing::Nowhere | Typing::Search) => self.planner.update(cx, |p, cx| if shift { p.redo(cx) } else { p.undo(cx) }),
            "+" | "=" => self.zoom(ZOOM_STEP, cx),
            "-" => self.zoom(1.0 / ZOOM_STEP, cx),
            _ => return false,
        }
        true
    }
    fn zoom(&self, by: f64, cx: &mut Context<Self>) {
        self.planner.update(cx, |p, cx| p.zoom(by, p.view.width / 2.0, cx));
    }
    fn plain(&mut self, key: &str, typing: bool, held: bool, cx: &mut Context<Self>) -> bool {
        self.planner.update(cx, |p, cx| {
            // Also while typing in the search box
            match key {
                "down" => p.step_row(1, cx),
                "up" => p.step_row(-1, cx),
                "enter" if held => (),
                "enter" => p.add_current(cx),
                _ if typing => return false,
                "space" if held => (),
                "space" => p.toggle(cx),
                "+" | "=" => p.zoom(ZOOM_STEP, p.view.width / 2.0, cx),
                "-" => p.zoom(1.0 / ZOOM_STEP, p.view.width / 2.0, cx),
                "i" => p.cut(Edge::Start, cx),
                "o" => p.cut(Edge::End, cx),
                "l" if held => (),
                "l" => p.toggle_looping(Tool::Loop, cx),
                "x" if held => (),
                "x" => p.toggle_looping(Tool::Cut, cx),
                "b" if held => (),
                "b" => p.toggle_looping(Tool::Beats, cx),
                "backspace" | "delete" => p.remove_loop_here(cx),
                "f" => p.toggle_follow(cx),
                "s" | "n" => {
                    if let Some(file) = p.current_file() {
                        if key == "s" {
                            p.find_alike(&file, cx);
                        } else {
                            p.toggle_maybe(&file, cx);
                        }
                    }
                }
                "p" => p.listen_to_current(cx),
                "right" => p.step_key(1, cx),
                "left" => p.step_key(-1, cx),
                "m" => p.toggle_key_mode(cx),
                _ => return false,
            }
            true
        })
    }

    fn splitter(&self, height: f64, cx: &mut Context<Self>) -> impl IntoElement {
        let press = cx.listener(move |me, e: &MouseDownEvent, _, cx| {
            me.split = Some((height, f64::from(e.position.y)));
            cx.notify();
        });
        div()
            .id("splitter")
            .debug_selector(|| "splitter".into())
            .group("splitter")
            .h(px(SPLIT))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .map(raised)
            .border_b_1()
            .border_color(rgb(look::EDGE))
            .cursor(CursorStyle::ResizeUpDown)
            .on_mouse_down(MouseButton::Left, press)
            .child(div().w(px(44.0)).h(px(3.0)).rounded(px(1.0)).bg(rgb(0x0c0c0c)).group_hover("splitter", |s| s.bg(rgb(look::LIT))))
    }
    /// Watches the mouse all over the window while something is held
    fn watch_mouse(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity();
        let paint = move |_, (): (), window: &mut Window, _: &mut gpui::App| {
            let screen = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    screen.update(cx, |me, cx| me.mouse_moved(e, cx));
                }
            });
            let screen = me.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && e.button == MouseButton::Left {
                    screen.update(cx, |me, cx| {
                        me.split = None;
                        me.planner.update(cx, |p, cx| {
                            p.tree_edge = None;
                            p.let_go(e.click_count, cx);
                        });
                    });
                }
            });
        };
        canvas(|_, _, _| (), paint).absolute().size_0()
    }
    fn mouse_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if let Some((height, from)) = self.split {
            self.planner.update(cx, |p, cx| p.set_timeline_height(height + f64::from(event.position.y) - from, cx));
        }
        self.planner.update(cx, |p, cx| {
            p.stretch_tree(event.position.x, cx);
            p.carry(event.position, cx);
        });
    }
    /// The track that is carried from the list, beside the pointer
    fn ghost(&self, cx: &gpui::App) -> Option<AnyElement> {
        let p = self.planner.read(cx);
        let carried = p.carried.as_ref().filter(|c| c.on)?;
        let track = p.track(&carried.file)?;
        let ghost = div()
            .absolute()
            .left(carried.at.x + px(12.0))
            .top(carried.at.y + px(8.0))
            .max_w(px(420.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .p(px(5.0))
            .pr(px(12.0))
            .rounded(px(2.0))
            .bg(rgb(0x2a2a2a))
            .border_1()
            .border_color(rgb(look::DECK_B))
            .shadow_lg()
            .text_size(px(13.0))
            .whitespace_nowrap()
            .children(p.rows.cover(&carried.file).map(|c| img(c).size(px(28.0))))
            .child(div().font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(track.title.clone()))
            .child(div().min_w_0().truncate().text_color(rgb(0x999999)).child(track.artist.clone()));
        Some(deferred(ghost).with_priority(2).into_any_element())
    }
}

impl Render for Screen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let size = window.viewport_size();
        let bar = Bar { name: self.name.clone(), tempo: self.tempo.clone(), width: f32::from(size.width) };
        let tag = self.tag.clone();
        let (top, curtain, tags, playing, height) = self.planner.update(cx, |p, cx| {
            p.follow_sound(cx);
            (p.bar(&bar, cx), curtain(p.menu.as_ref(), cx), p.tag_panel(tag, cx), p.sound.is_playing(), p.timeline_height())
        });
        if playing {
            window.request_animation_frame();
        }
        let height = height.min(f64::from(size.height) - LIST).max(LOWEST);
        div()
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .bg(rgb(look::BACKGROUND))
            .text_color(rgb(look::TEXT))
            .font_family(look::FONT)
            .text_size(px(13.0))
            .track_focus(&self.focus)
            .capture_any_mouse_down(cx.listener(Self::pressed))
            .on_key_down(cx.listener(Self::key))
            .on_action(cx.listener(|me, _: &ExportNow, _, cx| me.unless_writing(cx, Planner::export_now)))
            .on_action(cx.listener(|me, _: &AutoExport, _, cx| me.unless_writing(cx, Planner::toggle_auto_export)))
            .on_action(cx.listener(|me, _: &ExportFolder, _, cx| me.unless_writing(cx, |p, cx| p.ask_for_export_folder(false, cx))))
            .child(top)
            .child(div().h(px(height as f32)).flex_none().child(gpui::AnyView::from(self.timeline.clone()).cached(StyleRefinement::default().size_full())))
            .child(self.splitter(height, cx))
            .child(div().flex_1().min_h_0().child(gpui::AnyView::from(self.list.clone()).cached(StyleRefinement::default().size_full())))
            .child(self.watch_mouse(cx))
            .children(curtain)
            .children(tags)
            .children(self.ghost(cx))
            .children(self.letter.clone())
    }
}
