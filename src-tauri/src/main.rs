#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use mix_planner::api::Api;
use mix_planner::play::Kind;
use std::sync::Arc;
use tauri::http::{header, Response};
use tauri::menu::{Menu, PredefinedMenuItem, Submenu};
use tauri::Manager;

fn main() {
    tauri::Builder::default()
        // Undo and Redo are left out: the timeline handles them itself
        .menu(|app| {
            let app_menu = Submenu::with_items(
                app,
                "Mix Planner",
                true,
                &[
                    &PredefinedMenuItem::about(app, None, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::hide(app, None)?,
                    &PredefinedMenuItem::hide_others(app, None)?,
                    &PredefinedMenuItem::separator(app)?,
                    &PredefinedMenuItem::quit(app, None)?,
                ],
            )?;
            let edit = Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &PredefinedMenuItem::cut(app, None)?,
                    &PredefinedMenuItem::copy(app, None)?,
                    &PredefinedMenuItem::paste(app, None)?,
                    &PredefinedMenuItem::select_all(app, None)?,
                ],
            )?;
            let window = Submenu::with_items(app, "Window", true, &[&PredefinedMenuItem::minimize(app, None)?, &PredefinedMenuItem::fullscreen(app, None)?])?;
            Menu::with_items(app, &[&app_menu, &edit, &window])
        })
        .setup(|app| {
            let env = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
            let p = app.path();
            let data = env("MIXPLANNER_DATA").map_or_else(|| p.app_data_dir(), Ok)?;
            let cache = env("MIXPLANNER_DATA").map(|d| d.join("cache")).map_or_else(|| p.app_cache_dir(), Ok)?;
            let output = if env("MIXPLANNER_SELFTEST").is_some() { Kind::Muted } else { Kind::Speakers };
            app.manage(Arc::new(Api::new(p.home_dir()?, data, cache, output)?));
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol("mp", |ctx, request, responder| {
            let api = ctx.app_handle().try_state::<Arc<Api>>().map(|s| s.inner().clone());
            std::thread::spawn(move || {
                let uri = request.uri();
                let r = match api {
                    Some(api) => api.handle(uri.path(), uri.query().unwrap_or(""), request.body()),
                    None => return responder.respond(Response::builder().status(503).body(Vec::new()).unwrap()),
                };
                responder.respond(
                    Response::builder()
                        .status(r.status)
                        .header(header::CONTENT_TYPE, r.mime)
                        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                        .header(header::CACHE_CONTROL, if r.cache { "max-age=86400" } else { "no-store" })
                        .body(r.body)
                        .unwrap(),
                );
            });
        })
        .run(tauri::generate_context!())
        .expect("Mix Planner could not start");
}
