//! Serves the UI and the same API over HTTP on this machine, so the QA can drive it in a real browser engine.
use mix_planner::api::Api;
use mix_planner::play::Kind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_http::{Header, Response, Server};

fn main() {
    let port = std::env::args().nth(1).unwrap_or("8766".into());
    let home = PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let data = PathBuf::from(std::env::var_os("MIXPLANNER_DATA").expect("MIXPLANNER_DATA"));
    let api = Arc::new(Api::new(home, data.clone(), data.join("cache"), Kind::Pretend).expect("start"));
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../dist").canonicalize().expect("run pnpm build:ui first");
    let server = Server::http(format!("127.0.0.1:{port}")).expect("port");
    println!("ready http://127.0.0.1:{port}");
    for mut request in server.incoming_requests() {
        let (api, ui) = (api.clone(), ui.clone());
        std::thread::spawn(move || {
            let url = request.url().to_string();
            let (path, query) = url.split_once('?').unwrap_or((&url, ""));
            let mut body = Vec::new();
            let _ = request.as_reader().read_to_end(&mut body);
            let (status, mime, bytes) = match path.strip_prefix("/api").filter(|p| p.starts_with('/')) {
                Some(p) => {
                    let r = api.handle(p, query, &body);
                    (r.status, r.mime, r.body)
                }
                None => {
                    let f = ui.join(if path == "/" { "index.html" } else { &path[1..] });
                    let mime = match f.extension().and_then(|e| e.to_str()) {
                        Some("html") => "text/html; charset=utf-8",
                        Some("css") => "text/css",
                        Some("js") => "text/javascript",
                        _ => "application/octet-stream",
                    };
                    match f.canonicalize().ok().filter(|f| f.starts_with(&ui)).and_then(|f| std::fs::read(f).ok()) {
                        Some(b) => (200, mime, b),
                        None => (404, "text/plain", Vec::new()),
                    }
                }
            };
            let h = |k: &str, v: &str| Header::from_bytes(k, v).unwrap();
            let _ = request
                .respond(Response::from_data(bytes).with_status_code(status).with_header(h("Content-Type", mime)).with_header(h("Cache-Control", "no-store")));
        });
    }
}
