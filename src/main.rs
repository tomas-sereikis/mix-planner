use gpui::{px, size, App, Bounds, Pixels, TaskExt, TitlebarOptions, WindowBounds, WindowOptions};
use mix_planner::app_menu::{Hide, HideOthers, Minimize, Quit};
use mix_planner::backend::{Backend, Folders};
use mix_planner::planner::window_place;
use mix_planner::play::Kind;
use mix_planner::report;
use mix_planner::screen::Screen;
use std::path::PathBuf;

const ID: &str = "com.tomassereikis.mixplanner";

fn folders() -> Result<Folders, String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    // The app of the App Store keeps everything in a folder of its own, where macOS moves what was there before it. The
    // other one goes on from there
    let own = home.join("Library/Containers").join(ID).join("Data");
    let moved = !home.join("Library/Application Support").join(ID).exists() && own.join("Library/Application Support").join(ID).exists();
    let from = if moved { own } else { home.clone() };
    // Another folder for trying things out
    let (data, cache) = match std::env::var_os("MIXPLANNER_DATA").map(PathBuf::from) {
        Some(data) => (data.clone(), data.join("cache")),
        None => (from.join("Library/Application Support").join(ID), from.join("Library/Caches").join(ID)),
    };
    Ok(Folders { home: access::home(&home), data, cache })
}

/// Where it was the last time, if that is still on a screen
fn place(kept: Option<[f32; 4]>, cx: &App) -> Bounds<Pixels> {
    let kept = kept.map(|[x, y, w, h]| Bounds { origin: gpui::point(px(x), px(y)), size: size(px(w), px(h)) });
    let seen = |b: &Bounds<Pixels>| cx.displays().iter().any(|d| d.bounds().intersect(b).size.width > px(200.0));
    kept.filter(seen).unwrap_or_else(|| Bounds::centered(None, size(px(1512.0), px(920.0)), cx))
}

fn open(cx: &mut App) -> Result<(), String> {
    let folders = folders()?;
    let data = folders.data.clone();
    report::watch(&data);
    cx.on_app_quit(move |_| {
        report::quit_well(&data);
        async {}
    })
    .detach();
    let backend = Backend::new(folders, Kind::Speakers)?;
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(place(window_place(&backend), cx))),
        titlebar: Some(TitlebarOptions { title: Some("Mix Planner".into()), ..TitlebarOptions::default() }),
        window_min_size: Some(size(px(1180.0), px(620.0))),
        // Beside Traktor it is looked at while the other one is in front
        inactive_frame_interval: None,
        ..WindowOptions::default()
    };
    cx.open_window(options, move |window, cx| {
        let screen = Screen::open(backend, window, cx);
        let planner = screen.read(cx).planner().clone();
        planner.update(cx, mix_planner::planner::Planner::look_for_changes);
        screen
    })
    .detach_and_log_err(cx);
    Ok(())
}

fn main() {
    gpui_platform::application().run(|cx| {
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &Hide, cx| cx.hide());
        cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
        cx.on_action(|_: &Minimize, cx| {
            if let Some(window) = cx.active_window() {
                let _ = window.update(cx, |_, window, _| window.minimize_window());
            }
        });
        mix_planner::prepare(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        if let Err(why) = open(cx) {
            eprintln!("{why}");
            cx.quit();
        }
        cx.activate(true);
    });
}
