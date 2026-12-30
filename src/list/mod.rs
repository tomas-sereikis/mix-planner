//! What could go into the mix: the filters on the left, the tracks on the right.
mod exporting;
mod filters;
mod keys;
mod rows;
mod tree;

pub use keys::by_semitones;

use crate::planner::{Menu, Planner, Special};
use crate::ui::controls::{button, field, key_cap, raised, tip};
use crate::ui::icons::{icon, Icon};
use crate::ui::look;
use crate::ui::text_input::TextInput;
use gpui::prelude::*;
use gpui::{div, px, rgb, uniform_list, AnyElement, Context, Div, Entity, ExternalPaths, FontWeight, ScrollStrategy, UniformListScrollHandle, Window};

/// Drawn anew only when something it shows has changed, not at every step of the playhead
pub struct ListView {
    planner: Entity<Planner>,
    search: Entity<TextInput>,
    scroll: UniformListScrollHandle,
    folders: UniformListScrollHandle,
}

impl ListView {
    pub fn new(planner: Entity<Planner>, search: Entity<TextInput>, cx: &mut Context<Self>) -> Self {
        cx.observe(&planner, |_, _, cx| cx.notify()).detach();
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self { planner, search, scroll: UniformListScrollHandle::new(), folders: UniformListScrollHandle::new() }
    }
}

impl Render for ListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (search, scroll) = (self.search.clone(), &self.scroll);
        let folders = self.folders.clone();
        let (side, tree, top, headings, count, note, listening, first) = self.planner.update(cx, |p, cx| {
            if std::mem::take(&mut p.list.reveal) {
                scroll.scroll_to_item(p.list.current, ScrollStrategy::Nearest);
            }
            (
                p.filter_panel(cx).into_any_element(),
                p.folder_tree(&folders, cx),
                p.list_top(search, cx),
                p.headings(cx),
                p.list.found.len(),
                p.empty_note(cx),
                p.sound.listened_share().is_some(),
                p.first_folder(cx),
            )
        });
        if listening {
            window.request_animation_frame();
        }
        let planner = self.planner.clone();
        let rows = uniform_list("rows", count, move |range, _, cx| planner.update(cx, |p, cx| p.track_rows(range, cx))).track_scroll(&self.scroll).size_full();
        let list = div().flex_1().min_w_0().flex().flex_col().child(top).child(headings).child(div().flex_1().min_h_0().map(|d| {
            if let Some(first) = first {
                d.child(first)
            } else if let Some(note) = note {
                d.child(note)
            } else {
                d.child(rows)
            }
        }));
        let dropped = cx.listener(|me: &mut Self, paths: &ExternalPaths, _, cx| me.planner.update(cx, |p, cx| p.add_folders(paths.paths().to_vec(), cx)));
        let line = div().absolute().inset_0().border_2().border_color(rgb(look::LIT)).invisible().group_drag_over::<ExternalPaths>("music", |s| s.visible());
        div()
            .id("music")
            .group("music")
            .relative()
            .size_full()
            .flex()
            .bg(rgb(look::WELL))
            .text_size(px(13.0))
            .text_color(rgb(look::TEXT))
            .on_drop(dropped)
            .child(side)
            .child(tree)
            .child(list)
            .child(line)
    }
}

impl Planner {
    fn list_top(&self, search: Entity<TextInput>, cx: &mut Context<Self>) -> Div {
        let (list, found) = (&self.list, self.list.found.len());
        let special = |id: &'static str, special: Special, label: String, about: &'static str| {
            button(id, label, list.filters.only == Some(special))
                .tooltip(tip(about))
                .on_click(cx.listener(move |me: &mut Self, _, _, cx| me.toggle_special(special, cx)))
        };
        let maybe = if list.maybe > 0 { format!("MAYBE {}", list.maybe) } else { "MAYBE".into() };
        let alike = list.alike.as_ref().map(|a| {
            let about = format!("Tracks in any key that sound like {}; choose a key to narrow them. Press to see the usual list again", a.title);
            let label = div().max_w(px(260.0)).truncate().child(format!("≈ {}  ×", a.title));
            button("alike", "", false).child(label).text_color(rgb(look::MOOD)).tooltip(tip(about)).on_click(cx.listener(|me, _, _, cx| me.stop_alike(cx)))
        });
        let everything = self.tracks.iter().filter(|t| !t.hidden).count();
        let by = self.narrowed_by();
        let narrowed = (!by.is_empty()).then(|| {
            let label = div().max_w(px(330.0)).truncate().child(by.join(" · "));
            button("narrowed", "", false)
                .child(label)
                .child(div().font_weight(FontWeight::BOLD).child("SHOW ALL"))
                .text_color(rgb(look::ENERGY))
                .tooltip(tip(format!("Only these are shown: {}. Press to see all {everything} tracks", by.join(", "))))
                .on_click(cx.listener(|me, _, _, cx| me.show_everything(cx)))
        });
        let mut count = if found < everything { format!("{found} of {everything}") } else { format!("{found} track{}", if found == 1 { "" } else { "s" }) };
        if let Some(a) = list.alike.as_ref().filter(|a| a.busy) {
            count += &format!(" · listening to the library {} / {}", a.known.len() + 1, self.comparable());
        }
        let hidden = (list.hidden > 0)
            .then(|| special("hidden", Special::Hidden, format!("HIDDEN {}", list.hidden), "Tracks you chose never to see; there they can be brought back"));
        div()
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(10.0))
            .border_b_1()
            .border_color(rgb(look::EDGE))
            .map(raised)
            .child(field().w(px(180.0)).child(search))
            .child(special("maybe", Special::Maybe, maybe, "Only the tracks marked for this mix").flex_row_reverse().child(icon(
                Icon::Flag,
                11.0,
                rgb(if list.filters.only == Some(Special::Maybe) { look::ON_LIT } else { look::QUIET }),
            )))
            .children(alike)
            .children(hidden)
            .child(div().flex_none().text_color(rgb(if narrowed.is_some() { look::TEXT } else { look::DIM })).text_size(px(12.0)).child(count))
            .children(narrowed)
            .child(
                button("reload", "", false)
                    .child(icon(Icon::Reload, 14.0, rgb(look::QUIET)))
                    .tooltip(tip("Read the music folder and Traktor again"))
                    .on_click(cx.listener(|me, _, _, cx| me.reload_library(cx))),
            )
            .child(Self::keys_help())
    }
    /// It gives way when there is no room
    fn keys_help() -> Div {
        let word = |text: &'static str| div().mr(px(9.0)).child(text).into_any_element();
        let key = |text: &'static str| key_cap(text).into_any_element();
        let help: [AnyElement; 17] = [
            key("↑"),
            key("↓"),
            key("P"),
            word("listen"),
            key("N"),
            word("maybe"),
            key("ENTER"),
            word("or drag: add"),
            key("SPACE"),
            word("play"),
            key("I"),
            key("O"),
            word("cut start / end"),
            key("⌘"),
            word("+ scroll zoom"),
            key("SHIFT"),
            word("+ drag: 32s"),
        ];
        let line = div().flex().flex_none().items_center().gap(px(3.0)).children(help);
        div().flex_1().min_w_0().overflow_hidden().flex().text_size(px(12.0)).text_color(rgb(look::DIM)).whitespace_nowrap().child(line)
    }
    /// What a new user sees instead of tracks
    fn first_folder(&self, cx: &mut Context<Self>) -> Option<Div> {
        if self.is_reading() || !self.list.tree.folders.is_empty() {
            return None;
        }
        let choose = button("first folder", "Choose folder…", true).on_click(cx.listener(|me, _, _, cx| me.ask_for_folder(cx)));
        let words = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .px(px(80.0))
            .py(px(40.0))
            .border_2()
            .border_dashed()
            .border_color(rgb(0x4a4a4a))
            .child(div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child("Drop your music folder here"))
            .child(div().mb(px(8.0)).text_color(rgb(look::DIM)).child("Your files are only read, never changed"))
            .child(choose);
        Some(div().size_full().flex().items_center().justify_center().child(words))
    }
    /// Why the list is empty, and the way out
    fn empty_note(&self, cx: &mut Context<Self>) -> Option<Div> {
        if !self.list.found.is_empty() || self.is_reading() {
            return None;
        }
        let here = self.count_here();
        let words = match self.list.filters.only {
            Some(Special::Maybe) => "Nothing is marked for this mix yet: press the flag on a track, or N.".to_string(),
            _ if here == 0 => "There is no music in these folders.".to_string(),
            _ => format!("{here} track{} here, but none fits the chosen filters.", if here == 1 { " is" } else { "s are" }),
        };
        let show = (self.list.filters.only.is_none() && here > 0)
            .then(|| button("show all here", format!("Show all {here}"), true).on_click(cx.listener(|me, _, _, cx| me.show_all_here(cx))));
        Some(div().size_full().flex().flex_col().items_center().justify_center().gap(px(12.0)).text_color(rgb(look::DIM)).child(words).children(show))
    }
    /// Closes a menu that belongs to a row
    fn is_track_menu(&self, file: &str) -> bool {
        matches!(&self.menu, Some(Menu::Track(f, _)) if f == file)
    }
}
