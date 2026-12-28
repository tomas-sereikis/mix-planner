//! The line under the folders that tells where mixes are exported to, and its menu.
use crate::export::Format;
use crate::planner::{Menu, Planner, Progress, EVERY};
use crate::ui::controls::{lip, raised, tip, ROUND};
use crate::ui::icons::{icon, Icon};
use crate::ui::look;
use crate::ui::menus::{menu, under, Item, Look};
use gpui::prelude::*;
use gpui::{div, px, relative, rgb, AnyElement, Context, Div, FontWeight, Stateful};
use std::path::Path;

impl Planner {
    pub(super) fn export_line(&self, cx: &mut Context<Self>) -> Div {
        let set = &self.exporting.set;
        let ready = if set.auto { look::GOOD } else { 0x555555 };
        let (state, tone): (String, u32) = match (&self.exporting.progress, self.exporting.folder_name()) {
            (Progress::Waiting(passed), _) => (format!("in {} s", EVERY.saturating_sub(*passed)), look::ENERGY),
            (Progress::Writing, _) => ("exporting…".into(), look::ENERGY),
            (Progress::Done, _) => ("exported ✓".into(), look::GOOD),
            (Progress::Failed(_), _) => ("failed".into(), look::BAD),
            (Progress::Idle, None) => ("choose a folder".into(), ready),
            (Progress::Idle, _) if set.auto && self.papers.is_untitled() && !self.mix.clips.is_empty() => ("name the mix first".into(), ready),
            (Progress::Idle, Some(folder)) => (folder, ready),
        };
        let share = match self.exporting.progress {
            Progress::Waiting(passed) => passed as f32 / EVERY as f32,
            Progress::Writing => 1.0,
            _ => 0.0,
        };
        let about = match &self.exporting.progress {
            Progress::Failed(why) => why.clone(),
            _ => "Writes the mix as a playlist for your DJ software: now (⌘E), or by itself after changes, at most once a minute".into(),
        };
        let bar = div().absolute().left_0().bottom_0().h(px(2.0)).w(relative(share)).bg(rgb(look::ENERGY));
        let open = self.menu == Some(Menu::Export);
        let line = raised(div())
            .id("export")
            .debug_selector(|| "export".into())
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
            .tooltip(tip(about))
            .child(div().size(px(7.0)).flex_none().rounded_full().bg(rgb(tone)))
            .child("Export")
            .child(div().flex_1().min_w_0().truncate().text_color(rgb(look::DIM)).child(state))
            .child(self.auto_box(cx))
            .child(bar)
            .child(icon(Icon::Down, 8.0, rgb(look::DIM)))
            .on_click(cx.listener(|me, _, _, cx| me.toggle_menu(Menu::Export, cx)));
        under(line, open.then(|| self.export_menu(cx))).flex_none()
    }
    /// A box to tick
    fn auto_box(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let on = self.exporting.set.auto;
        let mark = div()
            .size(px(13.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ROUND))
            .border_1()
            .border_color(rgb(if on { look::LIT } else { 0x555555 }))
            .text_size(px(10.0))
            .font_weight(FontWeight::BOLD)
            .when(on, |b| b.bg(rgb(look::LIT)).text_color(rgb(look::ON_LIT)).child("✓"));
        div().id("auto export").debug_selector(|| "auto export".into()).flex().flex_none().items_center().gap(px(5.0)).child(mark).child("Auto").on_click(
            cx.listener(|me, _, _, cx| {
                cx.stop_propagation();
                me.toggle_auto_export(cx);
            }),
        )
    }
    /// It stays open while things are ticked
    fn export_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let set = &self.exporting.set;
        let now = |me: &mut Self, cx: &mut Context<Self>| {
            me.close_menu(cx);
            me.export_now(cx);
        };
        let mut items = vec![Item::new("Export now", now).note("⌘E"), Item::new("Auto export", Self::toggle_auto_export).check(set.auto)];
        for (i, format) in Format::ALL.into_iter().enumerate() {
            let item = Item::new(format!("For {}", format.software()), move |me: &mut Self, cx| me.toggle_export_format(format, cx));
            items.push(item.check(set.formats.contains(&format)).apart(i == 0));
        }
        items.push(Item::new("Export folder…", |me: &mut Self, cx| me.ask_for_export_folder(false, cx)).apart(true));
        if let Some(folder) = set.folder.clone() {
            let show = move |me: &mut Self, cx: &mut Context<Self>| {
                me.close_menu(cx);
                cx.reveal_path(Path::new(&folder));
            };
            items.push(Item::new("Show in Finder", show));
        }
        menu(items, Look { width: 220.0, stays: true, at: None }, cx)
    }
}
