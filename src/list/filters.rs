use crate::model::relate;
use crate::model::search::KeyChoice;
use crate::model::KeyRelation;
use crate::planner::{Menu, OfferAfter, Planner};
use crate::ui::controls::{button, field, heading, key_cap, tip};
use crate::ui::look::{self, faint, key_tone};
use crate::ui::menus::{menu, under, Item, Look};
use gpui::prelude::*;
use gpui::{div, px, rgb, AnyElement, Context, Div, FontWeight, SharedString};

const WIDTH: f32 = 250.0;
const TOLERANCES: [(&str, Option<f64>); 4] = [("±3%", Some(3.0)), ("±6%", Some(6.0)), ("±10%", Some(10.0)), ("ANY", None)];
const AFTER: [(OfferAfter, &str); 3] =
    [(OfferAfter::Playhead, "Track at the playhead"), (OfferAfter::Last, "Last track of the mix"), (OfferAfter::Own, "Nothing: my own choice")];
const ADDED: [(i64, &str); 3] = [(0, "Any time"), (30, "Last 30 days"), (90, "Last 90 days")];
const CHOICES: [(KeyChoice, &str, u32, &str); 6] = [
    (KeyChoice::Matching, "MATCHING", look::TEXT, "This key, those next to it, and energy +2"),
    (KeyChoice::Exact, "EXACT", look::TEXT, "Only this key"),
    (KeyChoice::Smooth, "SMOOTH", look::GOOD, "This key, one step either way, or the other mode at the same place"),
    (KeyChoice::Up, "ENERGY ↑", look::ENERGY, "Up a whole tone (+2) or a semitone (+7): lifts the energy. Best with a short transition"),
    (KeyChoice::Mood, "MOOD", look::MOOD, "Between minor and major: a step away, or on the same note (±3)"),
    (KeyChoice::Down, "ENERGY ↓", look::CALM, "Down a whole tone (−2) or a semitone (−7): calms down. Best with a short transition"),
];

/// Years counted from this one
fn years() -> [(i32, String); 5] {
    // A year has 365.2425 days
    let now = 1970 + (crate::store::now_ms() as f64 / 1000.0 / 86_400.0 / 365.2425) as i32;
    [
        (0, "All".into()),
        (now, now.to_string()),
        (now - 1, format!("{} and newer", now - 1)),
        (now - 5, format!("{} and newer", now - 5)),
        (-2010, "Classics, up to 2010".into()),
    ]
}

impl Planner {
    /// The panel beside the list
    pub(super) fn filter_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let part = |head: Div, body: AnyElement| div().flex().flex_col().flex_none().gap(px(6.0)).child(head).child(body);
        let filters = &self.list.filters;
        let after = AFTER.iter().find(|a| a.0 == self.list.offer_after).map_or("", |a| a.1);
        let years = years();
        let year = years.iter().find(|y| y.0 == filters.year).map_or(filters.year.to_string(), |y| y.1.clone());
        let added = ADDED.iter().find(|a| a.0 == filters.added).map_or("", |a| a.1);
        let folders = match &filters.folders[..] {
            [] => "All".to_string(),
            [one] => one.clone(),
            [first, rest @ ..] => format!("{first} +{}", rest.len()),
        };
        let choices = |items: Vec<Item>, stays: bool, cx: &mut Context<Self>| menu(items, Look { width: WIDTH - 25.0, stays, at: None }, cx);
        let after_menu = |cx: &mut Context<Self>| {
            let item = |(after, label): (OfferAfter, &'static str)| {
                Item::new(label, move |me: &mut Self, cx| me.set_offer_after(after, cx)).on(after == self.list.offer_after)
            };
            choices(AFTER.map(item).into(), false, cx)
        };
        let year_menu = |cx: &mut Context<Self>| {
            choices(
                years.iter().cloned().map(|(year, label)| Item::new(label, move |me: &mut Self, cx| me.set_year(year, cx)).on(year == filters.year)).collect(),
                false,
                cx,
            )
        };
        let added_menu = |cx: &mut Context<Self>| {
            choices(ADDED.map(|(days, label)| Item::new(label, move |me: &mut Self, cx| me.set_added(days, cx)).on(days == filters.added)).into(), false, cx)
        };
        let folder_menu = |cx: &mut Context<Self>| {
            let mark = |on: bool| if on { "✓" } else { "" };
            let none = filters.folders.is_empty();
            let folder = |name: &String| {
                let (on, name) = (filters.folders.contains(name), name.clone());
                Item::new(name.clone(), move |me: &mut Self, cx| me.toggle_folder(Some(&name), cx)).on(on).note(mark(on))
            };
            let all = Item::new("All", |me: &mut Self, cx| me.toggle_folder(None, cx)).on(none).note(mark(none));
            // It stays open for the next one
            choices([all].into_iter().chain(self.list.folders.iter().map(folder)).collect(), true, cx)
        };
        let open = |menu: Menu| self.menu.as_ref() == Some(&menu);
        let after =
            Self::dropdown("after", after.into(), self.list.offer_after != OfferAfter::Playhead, Menu::After, open(Menu::After).then(|| after_menu(cx)), cx);
        let year = Self::dropdown("year", year.into(), filters.year != 0, Menu::Year, open(Menu::Year).then(|| year_menu(cx)), cx);
        let added = Self::dropdown("added", added.into(), filters.added != 0, Menu::Added, open(Menu::Added).then(|| added_menu(cx)), cx);
        let folders = Self::dropdown("folders", folders.into(), !filters.folders.is_empty(), Menu::Folders, open(Menu::Folders).then(|| folder_menu(cx)), cx);
        div()
            .id("filters")
            .w(px(WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .border_r_1()
            .border_color(rgb(0))
            .px(px(12.0))
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(part(heading("GOES AFTER"), after))
            .child(part(self.key_heading(cx), div().flex().flex_col().gap(px(6.0)).child(self.key_grid(cx)).child(self.key_choices(cx)).into_any_element()))
            .child(part(self.tempo_heading(), self.tolerances(cx)))
            .child(part(heading("YEAR"), year))
            .child(part(heading("ADDED"), added))
            .child(part(heading("FOLDER"), folders))
    }

    fn dropdown(id: &'static str, shown: SharedString, set: bool, opens: Menu, open: Option<AnyElement>, cx: &mut Context<Self>) -> AnyElement {
        let face = field()
            .id(id)
            .debug_selector(|| id.into())
            .w_full()
            .justify_between()
            .cursor_pointer()
            .hover(|s| s.border_color(rgb(0x555555)))
            .when(set, |b| b.text_color(rgb(look::DECK_B)))
            .on_click(cx.listener(move |me, _, _, cx| me.toggle_menu(opens.clone(), cx)))
            .child(div().min_w_0().truncate().child(shown))
            .child(div().text_size(px(10.0)).text_color(rgb(look::DIM)).child("▾"));
        under(face, open).into_any_element()
    }
    fn key_heading(&self, cx: &mut Context<Self>) -> Div {
        let all = button("all", "ALL", self.list.filters.all)
            .h(px(18.0))
            .px(px(7.0))
            .text_size(px(10.0))
            .tooltip(tip("Show every key and tempo"))
            .on_click(cx.listener(|me, _, _, cx| me.toggle_all(cx)));
        let keys = div().flex().items_center().gap(px(3.0)).child(all).child(key_cap("←")).child(key_cap("→")).child(key_cap("M"));
        div().flex().justify_between().items_center().child(heading("KEY")).child(keys)
    }
    fn key_grid(&self, cx: &mut Context<Self>) -> Div {
        let (filters, any) = (&self.list.filters, self.list.any_key_does());
        let cell = |key: String| {
            let relation = relate(&filters.key, &key);
            // The key itself is always shown, also when only others are offered
            let lit = !filters.all && !any && (relation == KeyRelation::Same || self.list.key_choice.offers(relation));
            let tone = key_tone(relation);
            let name = key.clone();
            div()
                .id(SharedString::from(key.clone()))
                .debug_selector(|| format!("key {key}"))
                .flex_1()
                .h(px(24.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(2.0))
                .border_1()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .map(|c| match (lit, relation) {
                    (false, _) => c.bg(rgb(0x0f0f0f)).border_color(rgb(look::LINE)).text_color(rgb(0x666666)),
                    (true, KeyRelation::Same) => c.bg(rgb(look::DECK_B)).border_color(rgb(look::DECK_B)).text_color(rgb(0)),
                    (true, _) => c.bg(rgb(0x0f0f0f)).border_color(faint(tone, 0.45)).text_color(rgb(tone)),
                })
                .hover(|s| s.border_color(rgb(0x777777)))
                .on_click(cx.listener(move |me, _, _, cx| me.choose_key(&name, cx)))
                .child(key)
        };
        let row = |(from, mode): (u32, char)| div().flex().gap(px(2.0)).children((from..from + 6).map(|n| cell(format!("{n}{mode}"))).collect::<Vec<_>>());
        div().flex().flex_col().gap(px(2.0)).children([(1, 'm'), (7, 'm'), (1, 'd'), (7, 'd')].map(row))
    }
    fn key_choices(&self, cx: &mut Context<Self>) -> Div {
        let chosen = !self.list.filters.all && !self.list.any_key_does();
        let choice = |&(choice, label, color, about): &(KeyChoice, &'static str, u32, &'static str)| {
            let on = chosen && choice == self.list.key_choice;
            button(label, label, on)
                .flex_1()
                .text_color(rgb(color))
                .tooltip(tip(about))
                .on_click(cx.listener(move |me, _, _, cx| me.set_key_choice(choice, cx)))
        };
        let row = |two: &[(KeyChoice, &'static str, u32, &'static str)]| div().flex().gap(px(3.0)).children(two.iter().map(choice).collect::<Vec<_>>());
        div().flex().flex_col().gap(px(3.0)).children(CHOICES.chunks(2).map(row).collect::<Vec<_>>())
    }
    fn tempo_heading(&self) -> Div {
        let tolerance = self.list.filters.tolerance.filter(|_| !self.list.filters.all);
        let around = |percent: f64| (self.offered_bpm() * (1.0 + percent / 100.0)).round();
        let range = tolerance.map_or("any".to_string(), |t| format!("{}–{}", around(-t), around(t)));
        div().flex().justify_between().child(heading("BPM")).child(div().text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).child(range))
    }
    fn tolerances(&self, cx: &mut Context<Self>) -> AnyElement {
        let filters = &self.list.filters;
        let choice = |(label, tolerance): (&'static str, Option<f64>)| {
            let on = !filters.all && filters.tolerance == tolerance;
            button(label, label, on).flex_1().px(px(0.0)).on_click(cx.listener(move |me: &mut Self, _, _, cx| me.set_tolerance(tolerance, cx)))
        };
        div().flex().gap(px(1.0)).children(TOLERANCES.map(choice)).into_any_element()
    }
}
