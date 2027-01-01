use super::by_semitones;
use crate::model::search::{Match, SortBy};
use crate::model::{relate, transposed, KeyRelation};
use crate::music::library::Track;
use crate::music::tempos::Tempos;
use crate::planner::{KeyOf, Menu, Planner};
use crate::timeline::short;
use crate::ui::controls::{raised, tip};
use crate::ui::icons::{icon, Icon};
use crate::ui::look::{self, faint, key_tone};
use crate::ui::menus::{menu, Item, Look};
use crate::ui::pen::Pen;
use gpui::prelude::*;
use gpui::{canvas, div, img, px, rgb, AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful};
use std::ops::Range;

const ROW: f32 = 52.0;
const COVER: f32 = 44.0;
const PARTS: [&str; 4] = ["KICK", "BASS", "GROOVE", "COLOR"];
const NEW_FOR: i64 = 30 * 86_400;
const GOLD: u32 = 0xe8b33a;

/// Widths of the columns after the title and the waveform, which share what is left
const BPM: f32 = 66.0;
const KEY: f32 = 56.0;
const STARS: f32 = 92.0;
const PLAYS: f32 = 58.0;
const YEAR: f32 = 54.0;
const ADDED: f32 = 104.0;
const HIDE: f32 = 24.0;

fn cell(width: f32) -> Div {
    div().w(px(width)).flex_none().pr(px(10.0)).truncate()
}
fn title_column() -> Div {
    div().flex_1().flex_basis(px(180.0)).min_w(px(130.0)).ml(px(12.0)).pr(px(10.0)).overflow_hidden()
}
fn wave_column() -> Div {
    div().flex_grow(1.0).flex_shrink(1.0).flex_basis(px(216.0)).min_w(px(90.0)).ml(px(4.0)).mr(px(12.0))
}
/// Unix seconds as year, month and day
fn date(seconds: i64) -> String {
    if seconds == 0 {
        return String::new();
    }
    // Days counted from the 1st of March of the year 0, when leap days fall on the ends of years
    let days = seconds.div_euclid(86_400) + 719_468;
    let (era, day) = (days.div_euclid(146_097), days.rem_euclid(146_097));
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let rest = day - (365 * year + year / 4 - year / 100);
    let month = (5 * rest + 2) / 153;
    let (d, m) = (rest - (153 * month + 2) / 5 + 1, if month < 10 { month + 3 } else { month - 9 });
    format!("{:04}-{m:02}-{d:02}", era * 400 + year + i64::from(m <= 2))
}

/// Both tempos of a track that changes it on the way
fn tempo(track: &Track) -> Div {
    match track.tempos.as_ref().and_then(Tempos::ends) {
        Some((first, last)) => cell(BPM).text_right().text_size(px(13.0)).text_color(rgb(look::ENERGY)).child(format!("{}→{}", short(first), short(last))),
        None => cell(BPM).text_right().child(track.bpm.map_or("NO BPM".into(), |b| format!("{b:.1}"))),
    }
}

impl Planner {
    pub(super) fn headings(&self, cx: &mut Context<Self>) -> Div {
        let sorted = self.list.sort;
        let link = |label: &'static str, sort: SortBy| {
            let on = sort == sorted;
            div()
                .id(label)
                .debug_selector(|| format!("sort {label}"))
                .cursor_pointer()
                .when(on, |d| d.text_color(rgb(0xffffff)))
                .on_click(cx.listener(move |me: &mut Self, _, _, cx| me.sort_by(sort, cx)))
                .child(if on { format!("{label} ▾") } else { label.into() })
        };
        let right = |width: f32| cell(width).flex().justify_end();
        div()
            .h(px(24.0))
            .flex_none()
            .flex()
            .items_center()
            .px(px(10.0))
            .map(raised)
            .border_b_1()
            .border_color(rgb(look::EDGE))
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(look::DIM))
            .whitespace_nowrap()
            .child(cell(34.0).child("#"))
            .child(div().w(px(COVER)).flex_none())
            .child(title_column().flex().gap(px(8.0)).child(link("TITLE", SortBy::Title)).child("/").child(link("ARTIST", SortBy::Artist)))
            .child(wave_column())
            .child(right(BPM).child(link("BPM", SortBy::Bpm)))
            .child(cell(KEY).child(link("KEY", SortBy::Key)))
            .child(cell(STARS).child(link("RATING", SortBy::Stars)))
            .child(right(PLAYS).child(link("PLAYS", SortBy::Plays)))
            .child(right(YEAR).child(link("YEAR", SortBy::Year)))
            .child(cell(ADDED).child(link("ADDED", SortBy::Added)))
            .child(div().w(px(HIDE)).flex_none())
    }

    pub(super) fn track_rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let rows: Vec<(usize, Match)> = range.filter_map(|i| Some((i, *self.list.found.get(i)?))).collect();
        let files = rows.iter().map(|(_, m)| self.tracks[m.index].file.clone()).collect();
        self.want_rows(files, cx);
        rows.into_iter().map(|(i, found)| self.track_row(i, found, cx).into_any_element()).collect()
    }
    fn track_row(&self, i: usize, found: Match, cx: &mut Context<Self>) -> Stateful<Div> {
        let track = &self.tracks[found.index];
        let (current, heard) = (i == self.list.current, self.sound.listened() == Some(&track.file));
        let ground = match (current, i % 2) {
            (true, _) => look::CHOSEN,
            (_, 0) => look::WELL,
            _ => 0x191919,
        };
        let quiet = rgb(if current { 0xb4c4e4 } else { look::DIM });
        let (file, menu_file, hovered) = (track.file.clone(), track.file.clone(), track.file.clone());
        let group = format!("row {i}");
        div()
            .id(i)
            .debug_selector(|| group.clone())
            .group(group.clone())
            .h(px(ROW))
            .w_full()
            .flex()
            .items_center()
            .px(px(10.0))
            .bg(rgb(ground))
            .when(!current, |r| r.hover(|s| s.bg(rgb(0x242424))))
            .border_b_1()
            .border_color(rgb(0x191919))
            .text_size(px(14.0))
            .whitespace_nowrap()
            .cursor_pointer()
            // Without a tempo it can only be listened to
            .when(track.bpm.is_none() || track.away, |r| r.opacity(0.45))
            .on_hover(cx.listener(move |me, on: &bool, _, _| {
                if *on {
                    me.rows.hovered = Some(hovered.clone());
                }
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(move |me, e: &MouseDownEvent, _, cx| me.take_row(i, &file, e.position, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                    me.highlight(i, cx);
                    me.toggle_menu(Menu::Track(menu_file.clone(), e.position), cx);
                }),
            )
            .child(self.mark(i, track, &group, cx))
            .child(self.cover(i, track, heard, cx))
            .child(self.names(track))
            .child(self.wave(i, track, heard, cx))
            .child(tempo(track))
            .child(self.key(i, track, found.relation, cx))
            .child(self.stars(i, track, cx))
            .child(cell(PLAYS).text_right().text_color(quiet).child(if track.plays > 0 { track.plays.to_string() } else { String::new() }))
            .child(cell(YEAR).text_right().text_color(quiet).child(track.year.map(|y| y.to_string()).unwrap_or_default()))
            .child(cell(ADDED).text_color(quiet).child(date(track.added)))
            .child(self.hide_button(i, track, &group, cx))
            .children(self.is_track_menu(&track.file).then(|| self.track_menu(track, cx)))
    }

    /// A part of a row that does something of its own when it is pressed
    fn part(&self, name: &str, i: usize, act: impl Fn(&mut Self, &MouseDownEvent, &mut Context<Self>) + 'static, cx: &mut Context<Self>) -> Stateful<Div> {
        let name = format!("{name} {i}");
        let press = cx.listener(move |me: &mut Self, e: &MouseDownEvent, window: &mut gpui::Window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            me.highlight(i, cx);
            act(me, e, cx);
        });
        div().id(gpui::SharedString::from(name.clone())).debug_selector(|| name).on_mouse_down(MouseButton::Left, press)
    }
    /// Its number; under the mouse and on marked tracks the flag
    fn mark(&self, i: usize, track: &Track, group: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let (file, marked) = (track.file.clone(), self.papers.is_maybe(&track.file));
        let flag = div().absolute().left_0().child(icon(Icon::Flag, 14.0, rgb(if marked { look::DECK_B } else { 0x777777 })));
        let number = div().text_color(rgb(look::DIM)).child((i + 1).to_string());
        self.part("maybe", i, move |me, _, cx| me.toggle_maybe(&file, cx), cx)
            .w(px(34.0))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .relative()
            .tooltip(tip("Maybe for this mix (N)"))
            .map(|d| if marked { d } else { d.child(number.group_hover(group.to_string(), |s| s.invisible())) })
            .child(if marked { flag } else { flag.invisible().group_hover(group.to_string(), |s| s.visible()) })
    }
    fn cover(&self, i: usize, track: &Track, heard: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let sign = match (heard, self.sound.listened_share()) {
            (true, Some(_)) => icon(Icon::Stop, 14.0, rgb(0xffffff)).into_any_element(),
            (true, None) => "…".into_any_element(),
            _ => icon(Icon::Play, 16.0, rgb(0xffffff)).into_any_element(),
        };
        let group = format!("cover {i}");
        let button =
            div().absolute().inset_0().flex().items_center().justify_center().bg(faint(0, 0.55)).text_size(px(15.0)).text_color(rgb(0xffffff)).child(sign);
        let file = track.file.clone();
        // It can also be taken by its cover, so a press only counts once it is let go
        div()
            .id(gpui::SharedString::from(group.clone()))
            .debug_selector(|| group.clone())
            .group(group.clone())
            .relative()
            .size(px(COVER))
            .flex_none()
            .rounded(px(2.0))
            .overflow_hidden()
            .bg(rgb(0x2a2a2a))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |me, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    me.take_cover(i, &file, e.position, cx);
                }),
            )
            .children(self.rows.cover(&track.file).map(|c| img(c).size(px(COVER)).rounded(px(2.0))))
            .child(if heard { button } else { button.invisible().group_hover(group, |s| s.visible()) })
    }
    fn names(&self, track: &Track) -> Div {
        let is_new = track.added > (crate::store::now_ms() / 1000) as i64 - NEW_FOR;
        let new = is_new.then(|| div().flex_none().text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(rgb(look::DECK_B)).child("NEW"));
        let in_mix = self.mix.clips.iter().any(|c| c.track.file == track.file).then(|| {
            let sign = div().flex_none().px(px(4.0)).rounded(px(2.0)).bg(faint(look::GOOD, 0.2)).text_color(rgb(look::GOOD));
            sign.text_size(px(10.0)).line_height(px(14.0)).font_weight(FontWeight::BOLD).child("IN MIX")
        });
        let close = self.list.alike.as_ref().and_then(|a| a.known.get(&track.file)).map_or([false; 4], |a| a.close);
        let part = |name: &'static str| {
            div()
                .flex_none()
                .px(px(4.0))
                .rounded(px(2.0))
                .border_1()
                .border_color(faint(look::MOOD, 0.5))
                .text_color(rgb(look::MOOD))
                .text_size(px(9.5))
                .line_height(px(12.0))
                .font_weight(FontWeight::BOLD)
                .child(name)
        };
        let parts = PARTS.into_iter().zip(close).filter(|(_, close)| *close).map(|(name, _)| part(name));
        let title = div().min_w_0().truncate().text_size(px(14.5)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xeeeeee)).child(track.title.clone());
        let artist = div().min_w_0().truncate().child(track.artist.clone());
        title_column()
            .child(div().flex().items_center().gap(px(6.0)).child(title).children(in_mix).children(new))
            .child(div().flex().items_center().gap(px(5.0)).mt(px(1.0)).text_size(px(13.0)).text_color(rgb(0x949494)).children(parts).child(artist))
    }
    /// The whole track: all of it can be pressed to play from there
    fn wave(&self, i: usize, track: &Track, heard: bool, cx: &mut Context<Self>) -> Div {
        let (overview, place) = (self.rows.overview(&track.file), self.sound.listened_share().filter(|_| heard));
        let (file, shown) = (track.file.clone(), track.file.clone());
        let planner = cx.entity();
        let paint = move |bounds: gpui::Bounds<gpui::Pixels>, (): (), window: &mut gpui::Window, cx: &mut gpui::App| {
            let (width, height) = (f64::from(bounds.size.width), f64::from(bounds.size.height));
            if let Some(bands) = &overview {
                // Whole pixels of the screen, or it would be blurred
                let density = window.scale_factor();
                let [w, h] = [bounds.size.width, bounds.size.height].map(|v| (f32::from(v) * density) as u32);
                let whole = |v: gpui::Pixels| px((f32::from(v) * density).round() / density);
                let picture = planner.update(cx, |p, cx| p.rows.wave(&shown, bands, [w, h], cx));
                let size = gpui::size(px(w as f32 / density), px(h as f32 / density));
                let place = gpui::Bounds { origin: gpui::point(whole(bounds.left()), whole(bounds.top())), size };
                let _ = window.paint_image(place, place, gpui::Corners::default(), picture, 0, false);
            }
            let mut pen = Pen { window, cx, origin: bounds.origin };
            if let Some(share) = place {
                pen.rect([share * width - 1.0, -2.0, 2.0, height + 4.0], rgb(look::PLAYHEAD));
            }
            // The same for every row
            planner.update(cx, |p, _| p.wave_column = (bounds.left(), bounds.size.width));
        };
        let press = self.part(
            "wave",
            i,
            move |me, e, cx| {
                let (left, width) = me.wave_column;
                me.listen(&file, Some(f64::from((e.position.x - left) / width).clamp(0.0, 0.99)), cx);
            },
            cx,
        );
        let ground = |s: gpui::StyleRefinement| s.bg(rgb(0x0d0d0d));
        wave_column().h(px(46.0)).child(
            press
                .size_full()
                .rounded(px(2.0))
                .cursor_text()
                .tooltip(tip("Click to play from here"))
                .when(heard, |d| d.bg(rgb(0x0d0d0d)))
                .group_hover(format!("row {i}"), ground)
                .child(canvas(|_, _, _| (), paint).size_full()),
        )
    }
    fn key(&self, i: usize, track: &Track, found: KeyRelation, cx: &mut Context<Self>) -> Stateful<Div> {
        let (file, semitones) = (track.file.clone(), self.tuned(&track.file));
        // Tried in another key it may go or not
        let relation = if semitones == 0 { found } else { relate(&self.list.filters.key, &transposed(&track.key, semitones)) };
        let shown = if track.key.is_empty() { "—".to_string() } else { transposed(&track.key, semitones) };
        let by = (semitones != 0).then(|| div().text_size(px(10.5)).child(by_semitones(semitones)));
        self.part("track key", i, move |me, e, cx| me.open_key_menu(KeyOf::Track(file.clone()), e.position, cx), cx)
            .w(px(KEY))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.0))
            .font_weight(FontWeight::BOLD)
            .when(relation != KeyRelation::Clash, |d| d.text_color(rgb(key_tone(relation))))
            .hover(|s| s.underline())
            .tooltip(tip("Find by this key, or listen to the track in another one"))
            .child(shown)
            .children(by)
    }
    fn stars(&self, i: usize, track: &Track, cx: &mut Context<Self>) -> Div {
        let star = |n: u8| {
            let file = track.file.clone();
            self.part(&format!("star {n} of"), i, move |me, _, cx| me.rate(&file, n, cx), cx)
                .py(px(8.0))
                .pr(px(2.0))
                .text_color(if n <= track.stars { rgb(GOLD) } else { faint(0xffffff, 0.16) })
                .hover(|s| s.text_color(rgb(0xffd35c)))
                .child("★")
        };
        cell(STARS).flex().text_size(px(12.5)).children((1..=5).map(star).collect::<Vec<_>>())
    }
    fn hide_button(&self, i: usize, track: &Track, group: &str, cx: &mut Context<Self>) -> Stateful<Div> {
        let file = track.file.clone();
        let (sign, about) = if track.hidden { ("↺", "Show it in the lists again") } else { ("×", "Never show this track again") };
        self.part("hide", i, move |me, _, cx| me.hide(&file, cx), cx)
            .w(px(HIDE))
            .h_full()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(18.0))
            .text_color(rgb(0x888888))
            .invisible()
            .group_hover(group.to_string(), |s| s.visible())
            .hover(|s| s.bg(rgb(look::BAD)).text_color(rgb(0xffffff)))
            .tooltip(tip(about))
            .child(sign)
    }

    /// Everything that can be done with a track, on the right mouse button
    fn track_menu(&self, track: &Track, cx: &mut Context<Self>) -> AnyElement {
        let file = || track.file.clone();
        let (f1, f2, f3, f4, key) = (file(), file(), file(), file(), track.key.clone());
        let mut items = vec![
            Item::new(if self.sound.listened() == Some(&track.file) { "Stop listening" } else { "Listen" }, Self::listen_to_current).note("P"),
            Item::new("Add to the mix", Self::add_current).note("Enter"),
            Item::new(if self.papers.is_maybe(&track.file) { "No longer maybe" } else { "Maybe for this mix" }, move |me: &mut Self, cx| {
                me.toggle_maybe(&f1, cx);
            })
            .note("N"),
            Item::new("Find what sounds alike", move |me: &mut Self, cx| me.find_alike(&f2, cx)).note("S"),
        ];
        if !key.is_empty() {
            items.push(Item::new(format!("Show what goes after {key}"), move |me: &mut Self, cx| me.choose_key(&key, cx)));
        }
        let place = if let Some(Menu::Track(_, at)) = &self.menu { *at } else { gpui::Point::default() };
        items.push(Item::new("Listen in another key…", move |me: &mut Self, cx| me.open_key_menu(KeyOf::Track(f4.clone()), place, cx)));
        items.push(
            Item::new(if track.hidden { "Show in the lists again" } else { "Never show again" }, move |me: &mut Self, cx| me.hide(&f3, cx))
                .danger(!track.hidden),
        );
        let at = if let Some(Menu::Track(_, at)) = &self.menu { Some(*at) } else { None };
        menu(items, Look { width: 240.0, stays: false, at }, cx)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn dates() {
        for (seconds, shown) in [(0, ""), (86_400, "1970-01-02"), (951_782_400, "2000-02-29"), (1_798_243_200, "2026-12-26"), (1_767_225_599, "2025-12-31")] {
            assert_eq!(super::date(seconds), shown);
        }
    }
}
