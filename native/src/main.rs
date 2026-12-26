use gpui::{px, size, App, AppContext, Bounds, KeyBinding, Menu, MenuItem, TaskExt, TitlebarOptions, WindowBounds, WindowOptions};
use mix_planner::api::Api;
use mix_planner::play::Kind;
use mix_planner_native::backend::Backend;
use mix_planner_native::screen::Screen;
use std::path::{Path, PathBuf};

gpui::actions!(mix_planner, [Quit]);

/// The app whose mixes are tried here. They are copied, so that nothing done here changes them
const ORIGINAL: &str = "com.tomassereikis.mixplanner";
const OWN: &str = "com.tomassereikis.mixplanner.gpui";

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to.join("mixes"))?;
    for name in ["marks.json", "grids.json", "settings.json"] {
        if from.join(name).exists() {
            std::fs::copy(from.join(name), to.join(name))?;
        }
    }
    for file in std::fs::read_dir(from.join("mixes"))?.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
        std::fs::copy(file.path(), to.join("mixes").join(file.file_name()))?;
    }
    Ok(())
}

fn open(cx: &mut App) -> Result<(), String> {
    let home = PathBuf::from(std::env::var_os("HOME").ok_or("HOME is not set")?);
    let support = home.join("Library/Application Support");
    let data = support.join(OWN);
    if !data.exists() {
        copy(&support.join(ORIGINAL), &data).map_err(|e| format!("Cannot copy the mixes: {e}"))?;
    }
    // Waveforms and covers can be rebuilt, and are the same for both
    let api = Api::new(home.clone(), data.clone(), home.join("Library/Caches").join(ORIGINAL), Kind::Speakers)?;
    let bounds = Bounds::centered(None, size(px(1512.0), px(420.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions { title: Some("Mix Planner GPUI".into()), ..TitlebarOptions::default() }),
        // Side by side with Mix Planner it is to run as smoothly while the other one is in front
        inactive_frame_interval: None,
        window_min_size: Some(size(px(900.0), px(220.0))),
        ..WindowOptions::default()
    };
    let window = cx.open_window(options, move |window, cx| cx.new(|cx| Screen::new(Backend::new(api), data.join("views.json"), window, cx)));
    window.detach_and_log_err(cx);
    Ok(())
}

fn main() {
    gpui_platform::application().run(|cx| {
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.bind_keys([KeyBinding::new("cmd-q", Quit, None), KeyBinding::new("cmd-w", Quit, None)]);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.set_menus([Menu::new("Mix Planner GPUI").items([MenuItem::action("Quit", Quit)])]);
        if let Err(why) = open(cx) {
            eprintln!("{why}");
            cx.quit();
        }
        cx.activate(true);
    });
}
