//! Mix Planner: puts a DJ mix together before the set.
pub mod app_menu;
pub mod backend;
mod bar;
pub mod export;
mod list;
pub mod model;
pub mod mp3;
pub mod music;
pub mod planner;
pub mod play;
pub mod report;
pub mod score;
pub mod screen;
pub mod store;
mod timeline;
mod ui;

/// Called once, before the window opens
pub fn prepare(cx: &mut gpui::App) {
    ui::text_input::bind_keys(cx);
    app_menu::bind_keys(cx);
}
