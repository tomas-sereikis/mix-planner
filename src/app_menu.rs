//! The menu at the top of the screen.
use gpui::{App, KeyBinding, Menu, MenuItem, OsAction};

gpui::actions!(mix_planner, [Quit, Hide, HideOthers, Minimize, Cut, Copy, Paste, SelectAll, ExportNow, AutoExport, ExportFolder]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-w", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-e", ExportNow, None),
    ]);
}
/// Made anew when a check mark changes
pub fn set(auto_export: bool, cx: &mut App) {
    let app = [
        MenuItem::action("Hide Mix Planner", Hide),
        MenuItem::action("Hide Others", HideOthers),
        MenuItem::separator(),
        MenuItem::action("Quit Mix Planner", Quit),
    ];
    let export = [
        MenuItem::action("Export Now", ExportNow),
        MenuItem::action("Auto Export", AutoExport).checked(auto_export),
        MenuItem::separator(),
        MenuItem::action("Export Folder…", ExportFolder),
    ];
    let edit = [
        MenuItem::os_action("Cut", Cut, OsAction::Cut),
        MenuItem::os_action("Copy", Copy, OsAction::Copy),
        MenuItem::os_action("Paste", Paste, OsAction::Paste),
        MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
    ];
    let window = [MenuItem::action("Minimize", Minimize)];
    cx.set_menus([Menu::new("Mix Planner").items(app), Menu::new("Export").items(export), Menu::new("Edit").items(edit), Menu::new("Window").items(window)]);
}
