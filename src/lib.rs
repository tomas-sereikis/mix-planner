//! Mix Planner: puts a DJ mix together before the set.
pub mod backend;
mod bar;
mod list;
pub mod model;
pub mod music;
pub mod planner;
pub mod play;
pub mod score;
pub mod screen;
pub mod store;
mod timeline;
mod ui;

/// Called once, before the window opens
pub fn bind_keys(cx: &mut gpui::App) {
    ui::text_input::bind_keys(cx);
}
