//! Signs drawn as pictures: letters of a font look different in every size.
use gpui::prelude::*;
use gpui::{px, svg, Rgba, Svg};

#[derive(Clone, Copy)]
pub enum Icon {
    Undo,
    Redo,
    Play,
    Stop,
    Reload,
    Flag,
    Folder,
    Tracks,
    Add,
    Fold,
    Right,
    /// Opens a menu
    Down,
}
pub fn icon(icon: Icon, size: f32, color: Rgba) -> Svg {
    let picture: &[u8] = match icon {
        Icon::Undo => include_bytes!("../../assets/icons/undo.svg"),
        Icon::Redo => include_bytes!("../../assets/icons/redo.svg"),
        Icon::Play => include_bytes!("../../assets/icons/play.svg"),
        Icon::Stop => include_bytes!("../../assets/icons/stop.svg"),
        Icon::Reload => include_bytes!("../../assets/icons/reload.svg"),
        Icon::Flag => include_bytes!("../../assets/icons/flag.svg"),
        Icon::Folder => include_bytes!("../../assets/icons/folder.svg"),
        Icon::Tracks => include_bytes!("../../assets/icons/tracks.svg"),
        Icon::Add => include_bytes!("../../assets/icons/add.svg"),
        Icon::Fold => include_bytes!("../../assets/icons/fold.svg"),
        Icon::Right => include_bytes!("../../assets/icons/right.svg"),
        Icon::Down => include_bytes!("../../assets/icons/down.svg"),
    };
    svg().data(picture).size(px(size)).flex_none().text_color(color)
}
