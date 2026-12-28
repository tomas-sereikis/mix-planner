//! The music folders beside the tracks.
use crate::backend::{Collection, Traktor};
use crate::model::folders::Folder;
use crate::planner::{Menu, Planner};
use crate::ui::controls::{button, filled, heading, key_cap, lip, raised, tip};
use crate::ui::icons::{icon, Icon};
use crate::ui::look::{self, faint, tag_tones};
use crate::ui::menus::{menu, under, Item, Look};
use crate::ui::text_input::TextInput;
use gpui::prelude::*;
use gpui::{
    anchored, deferred, div, px, rgb, uniform_list, AnyElement, ClickEvent, Context, CursorStyle, Div, Entity, FontWeight, MouseButton, MouseDownEvent, Pixels,
    Point, SharedString, Stateful, UniformListScrollHandle,
};
use std::path::Path;

const ROW: f32 = 24.0;
const STEP: f32 = 13.0;

fn count(number: usize, width: f32, color: u32) -> Div {
    div().w(px(width)).flex_none().text_right().text_size(px(11.0)).text_color(rgb(color)).child(number.to_string())
}

impl Planner {
    pub(super) fn folder_tree(&self, rows: &UniformListScrollHandle, cx: &mut Context<Self>) -> AnyElement {
        let view = self.tree_view();
        let head = raised(div()).relative().child(lip()).h(px(34.0)).flex_none().flex().items_center().border_b_1().border_color(rgb(look::EDGE));
        let fold = |cx: &mut Context<Self>| {
            let about = if view.folded { "Show the folders" } else { "Hide the folders" };
            let sign = icon(if view.folded { Icon::Folder } else { Icon::Fold }, 13.0, rgb(look::QUIET));
            div()
                .id("fold tree")
                .debug_selector(|| "fold tree".into())
                .p(px(5.0))
                .cursor_pointer()
                .tooltip(tip(about))
                .child(sign)
                .on_click(cx.listener(|me, _, _, cx| me.fold_tree(cx)))
        };
        let column = div().h_full().flex_none().flex().flex_col().relative().bg(rgb(look::WELL)).border_r_1().border_color(rgb(look::EDGE));
        if view.folded {
            return column.w(px(26.0)).child(head.justify_center().child(fold(cx))).into_any_element();
        }
        let add = button("add folder", "ADD", false)
            .h(px(20.0))
            .px(px(7.0))
            .flex_row_reverse()
            .child(icon(Icon::Add, 9.0, rgb(look::LIT)))
            .tooltip(tip("Add a folder with music. It can also be dropped here from Finder"))
            .on_click(cx.listener(|me, _, _, cx| me.ask_for_folder(cx)));
        let head = head.gap(px(4.0)).pl(px(10.0)).pr(px(4.0)).child(heading("FOLDERS").flex_1()).child(add).child(fold(cx));
        let open = self.open_folders();
        let planner = cx.entity();
        // The first row is all tracks
        let list = uniform_list("tree", open.len() + 1, move |range, _, cx| {
            planner.update(cx, |p, cx| range.map(|i| if i == 0 { p.all_row(cx) } else { p.folder_row(open[i - 1], cx) }).collect())
        });
        column
            .w(px(view.width))
            .child(head)
            .child(div().flex_1().min_h_0().py(px(4.0)).child(list.track_scroll(rows).size_full()))
            .child(self.export_line(cx))
            .child(self.traktor_line(cx))
            .child(Self::tree_edge(cx))
            .into_any_element()
    }
    fn tree_edge(cx: &mut Context<Self>) -> Stateful<Div> {
        div()
            .id("tree edge")
            .debug_selector(|| "tree edge".into())
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(-3.0))
            .w(px(6.0))
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(MouseButton::Left, cx.listener(|me, e: &MouseDownEvent, _, cx| me.hold_tree_edge(e.position.x, cx)))
    }
    /// `id`: folders in different places may have the same name
    fn tree_row(id: String, name: String, chosen: bool) -> Stateful<Div> {
        div()
            .id(SharedString::from(id))
            .debug_selector(|| name)
            .h(px(ROW))
            .w_full()
            .flex()
            .items_center()
            .gap(px(5.0))
            .pr(px(10.0))
            .text_size(px(12.5))
            .whitespace_nowrap()
            .cursor_pointer()
            .map(|r| if chosen { r.bg(rgb(look::CHOSEN)).text_color(rgb(0xffffff)) } else { r.hover(|s| s.bg(rgb(0x222222))) })
    }
    /// Some tracks do not fit the filters: otherwise both numbers would be the same
    fn is_narrowed(&self) -> bool {
        self.list.tree.folders.iter().any(|f| f.fits < f.total)
    }
    fn all_row(&self, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.list.filters.folders.is_empty();
        let fits = self.list.tree.folders.iter().filter(|f| f.parent.is_none()).map(|f| f.fits).sum();
        Self::tree_row("all".into(), "folder all".into(), chosen)
            .pl(px(20.0))
            .child(icon(Icon::Tracks, 12.0, rgb(look::QUIET)))
            .child(div().flex_1().child("All tracks"))
            .children(self.is_narrowed().then(|| count(fits, 32.0, look::TEXT)))
            .child(count(self.tracks.len(), 34.0, look::DIM))
            .on_click(cx.listener(|me, _, _, cx| me.choose_all_folders(cx)))
            .into_any_element()
    }
    fn folder_row(&self, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let folder = &self.list.tree.folders[i];
        let chosen = self.list.filters.folders.contains(&folder.path);
        let (path, turned, asked) = (folder.path.clone(), folder.path.clone(), folder.path.clone());
        // The app of the App Store may only read what it was shown
        let closed = folder.closed.then(|| self.list.tree.root(i).path.clone());
        let arrow = div().id("turn").debug_selector(|| format!("turn {}", folder.name)).size(px(15.0)).flex_none().flex().items_center().justify_center().when(
            folder.has_folders,
            |a| {
                a.child(icon(if self.is_open(i) { Icon::Down } else { Icon::Right }, 9.0, rgb(look::DIM))).on_click(cx.listener(move |me, _, _, cx| {
                    cx.stop_propagation();
                    me.turn_folder(&turned, cx);
                }))
            },
        );
        let tones = self.tags();
        let tags = folder.tags.iter().map(|tag| {
            let tone = tones.iter().find(|(t, _)| t == tag).map_or(look::DIM, |t| t.1);
            div()
                .flex_shrink(1.0)
                .min_w(px(14.0))
                .max_w(px(70.0))
                .truncate()
                .px(px(4.0))
                .rounded(px(2.0))
                .text_size(px(9.5))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(faint(tone, 0.22))
                .text_color(rgb(tone))
                .child(tag.clone())
        });
        let name = div().flex_shrink(0.0).max_w_full().truncate().when(folder.depth == 0, |n| n.font_weight(FontWeight::SEMIBOLD)).child(folder.name.clone());
        let row = Self::tree_row(folder.path.clone(), format!("folder {}", folder.name), chosen)
            .pl(px(4.0 + folder.depth as f32 * STEP))
            .when(folder.fits == 0 || folder.away, |r| r.text_color(rgb(if chosen { look::TEXT } else { 0x666666 })))
            .child(arrow)
            .child(icon(Icon::Folder, 13.0, rgb(if folder.away { 0x555555 } else { look::QUIET })))
            .child(div().flex_1().min_w_0().overflow_hidden().flex().items_center().gap(px(4.0)).child(name).children(tags))
            .children((folder.away && !folder.closed).then(|| div().flex_none().text_size(px(10.0)).child("OFFLINE")))
            .children((folder.closed && folder.depth == 0).then(|| div().flex_none().text_color(rgb(look::LIT)).child("choose it")))
            .children((!folder.away && self.is_narrowed()).then(|| count(folder.fits, 32.0, if folder.fits > 0 { look::TEXT } else { 0x555555 })))
            .child(count(folder.total, 34.0, look::DIM))
            .on_click(cx.listener(move |me, e: &ClickEvent, _, cx| match &closed {
                Some(root) => me.ask_where_folder_is(root.clone(), cx),
                None => me.choose_folder(&path, e.modifiers().platform, cx),
            }))
            .on_mouse_down(MouseButton::Right, cx.listener(move |me, e: &MouseDownEvent, _, cx| me.toggle_menu(Menu::Folder(asked.clone(), e.position), cx)));
        match &self.menu {
            Some(Menu::Folder(open, at)) if *open == folder.path => row.child(Self::folder_menu(folder, *at, cx)).into_any_element(),
            _ => row.into_any_element(),
        }
    }
    fn folder_menu(folder: &Folder, at: Point<Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let path = || folder.path.clone();
        let (shown, tagged, moved, removed) = (path(), path(), path(), path());
        let mut items = vec![
            Item::new("Tag…", move |me: &mut Self, cx| me.open_tags(tagged.clone(), at, cx)),
            Item::new("Show in Finder", move |_: &mut Self, cx| cx.reveal_path(Path::new(&shown))),
        ];
        if folder.parent.is_none() {
            items.push(Item::new("It was moved: locate…", move |me: &mut Self, cx| me.ask_where_folder_is(moved.clone(), cx)).apart(true));
            items.push(Item::new("Remove from the app", move |me: &mut Self, cx| me.remove_folder(removed.clone(), cx)).danger(true));
        }
        menu(items, Look { width: 200.0, stays: false, at: Some(at) }, cx)
    }

    /// Where grids, ratings and plays come from
    fn traktor_line(&self, cx: &mut Context<Self>) -> Div {
        let (state, tone) = match self.list.traktor {
            Collection::Read { .. } => ("", look::GOOD),
            // The app of the App Store sees nothing it was not shown
            Collection::Missing if access::is_limited() => ("choose it", 0x555555),
            Collection::Missing => ("not found", 0x555555),
            Collection::Off => ("off", 0x555555),
            Collection::Damaged => ("cannot be read", look::BAD),
        };
        let line = raised(div())
            .id("traktor")
            .debug_selector(|| "traktor".into())
            .relative()
            .child(lip())
            .h(px(28.0))
            .flex()
            .items_center()
            .gap(px(7.0))
            .px(px(10.0))
            .border_t_1()
            .border_color(rgb(look::EDGE))
            .text_size(px(12.0))
            .cursor_pointer()
            .tooltip(tip("Beat grids, ratings and plays are taken from Traktor's collection, which is only read"))
            .child(div().size(px(7.0)).rounded_full().bg(rgb(tone)))
            .child("Traktor")
            .child(div().flex_1().text_color(rgb(look::DIM)).child(state))
            .child(icon(Icon::Down, 8.0, rgb(look::DIM)))
            .on_click(cx.listener(|me, _, _, cx| me.toggle_menu(Menu::Traktor, cx)));
        let items = |cx: &mut Context<Self>| {
            let chosen = matches!(self.list.traktor, Collection::Read { chosen: true });
            let off = self.list.traktor == Collection::Off;
            let find = Item::new("Find it by itself", |me: &mut Self, cx| me.use_traktor(Traktor::Auto, cx)).on(!chosen && !off);
            let mut items = vec![
                Item::new("Choose collection.nml…", Self::ask_for_collection).on(chosen),
                Item::new("Do without Traktor", |me: &mut Self, cx| me.use_traktor(Traktor::Off, cx)).on(off),
            ];
            if !access::is_limited() {
                items.insert(0, find);
            }
            menu(items, Look { width: 200.0, stays: false, at: None }, cx)
        };
        under(line, (self.menu == Some(Menu::Traktor)).then(|| items(cx))).flex_none()
    }

    /* ---------- tags ---------- */

    /// With their colours
    fn tags(&self) -> Vec<(String, u32)> {
        let tags = self.list.tree.tags();
        let tones = tag_tones(&tags);
        tags.into_iter().zip(tones).collect()
    }

    /// The tags of a folder: a field for a new one, and those in use to press
    pub fn tag_panel(&self, field: Entity<TextInput>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(Menu::Tags(path, at)) = &self.menu else { return None };
        let folder = self.list.tree.get(path)?;
        let tags = self.tags().into_iter().map(|(tag, tone)| {
            let (on, path) = (folder.tags.contains(&tag), path.clone());
            tag_button(&tag, tone, on).on_click(cx.listener(move |me, _, _, cx| me.tag_folder(&path, &tag, !on, cx)))
        });
        let tags: Vec<_> = tags.collect();
        let panel = raised(div())
            .id("tags")
            .rounded(px(2.0))
            .w(px(260.0))
            .p(px(12.0))
            .flex()
            .flex_col()
            .gap(px(9.0))
            .border_1()
            .border_color(rgb(0x4a4a4a))
            // Drawn after the rest, so the field takes no colour from the list
            .text_color(rgb(look::TEXT))
            .shadow_lg()
            .occlude()
            .child(div().flex().gap(px(6.0)).child(heading("TAGS OF")).child(div().min_w_0().truncate().text_size(px(11.0)).child(folder.name.clone())))
            .child(crate::ui::controls::field().w_full().child(field))
            .when(!tags.is_empty(), |p| p.child(div().flex().flex_wrap().gap(px(4.0)).children(tags)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .text_size(px(11.0))
                    .text_color(rgb(look::DIM))
                    .child(key_cap("ENTER"))
                    .child("adds it to every track inside"),
            );
        Some(deferred(anchored().snap_to_window_with_margin(px(8.0)).position(*at).child(panel)).with_priority(1).into_any_element())
    }
    /// Among the filters, once there is a tag
    pub(super) fn tag_filter(&self, cx: &mut Context<Self>) -> Option<Div> {
        let tags = self.tags();
        let tag = |(tag, tone): (String, u32)| {
            let on = self.list.filters.tags.contains(&tag);
            tag_button(&tag, tone, on).on_click(cx.listener(move |me: &mut Self, _, _, cx| me.toggle_tag_filter(&tag, cx)))
        };
        (!tags.is_empty()).then(|| div().flex().flex_wrap().gap(px(4.0)).children(tags.into_iter().map(tag).collect::<Vec<_>>()))
    }
}
fn tag_button(tag: &str, tone: u32, on: bool) -> Stateful<Div> {
    let look = button(format!("tag {tag}"), tag.to_string(), false).h(px(22.0)).px(px(8.0));
    if on {
        filled(look, tone)
    } else {
        look.text_color(rgb(tone))
    }
}
