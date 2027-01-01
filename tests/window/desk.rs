//! The whole window without a screen or a sound card: the mouse and keys go in, state and pictures come out.
use gpui::{
    point, px, size, AnyWindowHandle, Bounds, Entity, HeadlessAppContext, InputEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext,
};
use mix_planner::backend::{Backend, Folders};
use mix_planner::model::{Edge, LevelName, Mix};
use mix_planner::planner::Planner;
use mix_planner::play::Kind;
use mix_planner::screen::Screen;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub type Place = (f64, f64);
/// Tracks of the user's library, by words that find them
pub const SET: [&str; 4] = ["rave angel", "nifra - madness", "rave till my grave", "i feel u feel"];

pub struct Desk {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    planner: Entity<Planner>,
    pub data: PathBuf,
}

fn at((x, y): Place) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}
pub fn middle(b: Bounds<Pixels>) -> Place {
    (f64::from(b.center().x), f64::from(b.center().y))
}

impl Desk {
    /// The app with nothing saved yet
    pub fn new(name: &str) -> Self {
        let data = std::env::temp_dir().join(format!("mix-planner-window-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        Self::with_folders(data, &["~/Music/MusicLibrary"])
    }
    /// With other music folders
    pub fn with_folders(data: PathBuf, folders: &[&str]) -> Self {
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("settings.json"), serde_json::json!({ "folders": folders }).to_string()).unwrap();
        Self::open(data, 1512.0)
    }
    /// With the first few of `SET` in the mix, all of it in view
    pub fn with_set(name: &str, count: usize) -> Self {
        let mut desk = Self::new(name);
        for words in &SET[..count] {
            desk.add(words);
        }
        desk.click("fit");
        desk
    }
    pub fn open(data: PathBuf, width: f32) -> Self {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        // What was worked out about the tracks before is used: it would take minutes
        let (known, cache) = (home.join("Library/Caches/com.tomassereikis.mixplanner"), data.join("cache"));
        std::fs::create_dir_all(&cache).unwrap();
        for kind in ["covers", "waves", "overviews", "sounds", "unknown"] {
            std::fs::create_dir_all(known.join(kind)).unwrap();
            let _ = std::os::unix::fs::symlink(known.join(kind), cache.join(kind));
        }
        let _ = std::os::unix::fs::symlink(known.join("unknown"), data.join("unknown"));
        let backend = Backend::new(Folders { home, data: data.clone(), cache }, Kind::Pretend).unwrap();
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.allow_parking();
        cx.update(mix_planner::prepare);
        let mut planner = None;
        let window = cx
            .open_window(size(px(width), px(920.0)), |window, cx| {
                let screen = Screen::open(backend, window, cx);
                planner = Some(screen.read(cx).planner().clone());
                screen
            })
            .unwrap();
        let mut desk = Self { cx, window: window.into(), planner: planner.unwrap(), data };
        desk.settle();
        desk
    }
    /// Closes the app and opens it again
    pub fn reopen(mut self) -> Self {
        self.with(|p, _| {
            p.flush();
            p.keep_view();
        });
        let data = std::mem::take(&mut self.data);
        drop(self);
        Self::open(data, 1512.0)
    }
    /// The files of a folder of its data
    pub fn files(&self, folder: &str) -> usize {
        let is_mix = |p: &Path| p.extension().is_some_and(|e| e == "json");
        std::fs::read_dir(self.data.join(folder)).unwrap().flatten().filter(|f| is_mix(&f.path())).count()
    }

    pub fn settle(&mut self) {
        // What was drawn may ask for more
        for _ in 0..2 {
            self.cx.run_until_parked();
            self.frame();
        }
    }
    /// The screen is ready for the next picture
    pub fn frame(&mut self) {
        self.cx.update_window(self.window, |_, window, cx| window.simulate_next_frame(cx)).unwrap();
        self.cx.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
    }
    /// Lets real time pass, as it does for the sound
    pub fn wait(&mut self, seconds: f64) {
        let until = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(16));
            self.cx.advance_clock(Duration::from_millis(16));
            self.cx.run_until_parked();
            self.frame();
        }
    }
    /// Lets the clock of the window run on without waiting
    pub fn skip(&mut self, seconds: f64) {
        self.cx.advance_clock(Duration::from_secs_f64(seconds));
        self.settle();
    }
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&Planner) -> bool) {
        let began = Instant::now();
        while !self.with(|p, _| done(p)) {
            assert!(began.elapsed() < Duration::from_secs(150), "waited too long: {what}");
            self.wait(0.05);
            self.skip(0.5);
        }
    }
    pub fn with<R>(&mut self, act: impl FnOnce(&mut Planner, &mut gpui::Context<Planner>) -> R) -> R {
        let planner = self.planner.clone();
        self.cx.update(|cx| planner.update(cx, act))
    }
    pub fn mix(&mut self) -> Mix {
        self.with(|p, _| p.mix.clone())
    }
    pub fn titles(&mut self) -> Vec<String> {
        self.with(|p, _| p.mix.clips.iter().map(|c| c.track.title.clone()).collect())
    }
    /// Titles, keys, tempos and so on of the rows found
    pub fn rows<T>(&mut self, of: impl Fn(&mix_planner::music::library::Track) -> T) -> Vec<T> {
        self.with(|p, _| p.list.found.iter().map(|m| of(&p.tracks[m.index])).collect())
    }
    /// What is on the screen, a row of pixels after another
    pub fn picture(&mut self) -> image::RgbaImage {
        self.frame();
        self.cx.capture_screenshot(self.window).unwrap()
    }
    pub fn shot(&mut self, name: &str) {
        self.frame();
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/pictures");
        std::fs::create_dir_all(&folder).unwrap();
        self.cx.capture_screenshot(self.window).unwrap().save(folder.join(format!("{name}.png"))).unwrap();
    }

    /* ---------- mouse and keys ---------- */

    /// Where an element with a name is
    pub fn find(&mut self, name: &str) -> Option<Bounds<Pixels>> {
        let mut cx = TestAppContext::single();
        cx.app = self.cx.app.clone();
        VisualTestContext::from_window(self.window, &cx).debug_bounds(name.to_string().leak())
    }
    pub fn place(&mut self, name: &str) -> Place {
        middle(self.find(name).unwrap_or_else(|| panic!("“{name}” is not on the screen")))
    }
    pub fn send(&mut self, event: impl InputEvent) {
        self.cx.update_window(self.window, |_, window, cx| window.dispatch_event(event.to_platform_input(), cx)).unwrap();
        self.settle();
    }
    pub fn hover(&mut self, place: Place) {
        self.send(MouseMoveEvent { position: at(place), pressed_button: None, modifiers: Modifiers::default() });
    }
    pub fn down(&mut self, place: Place, button: MouseButton, click_count: usize) {
        self.send(MouseDownEvent { button, position: at(place), modifiers: Modifiers::default(), click_count, first_mouse: false });
    }
    pub fn up(&mut self, place: Place, button: MouseButton, click_count: usize) {
        self.send(MouseUpEvent { button, position: at(place), modifiers: Modifiers::default(), click_count });
    }
    pub fn click_at(&mut self, place: Place) {
        self.hover(place);
        self.down(place, MouseButton::Left, 1);
        self.up(place, MouseButton::Left, 1);
    }
    pub fn double_click_at(&mut self, place: Place) {
        self.click_at(place);
        self.down(place, MouseButton::Left, 2);
        self.up(place, MouseButton::Left, 2);
    }
    pub fn right_click_at(&mut self, place: Place) {
        self.hover(place);
        self.down(place, MouseButton::Right, 1);
        self.up(place, MouseButton::Right, 1);
    }
    pub fn click(&mut self, name: &str) {
        let place = self.place(name);
        self.click_at(place);
    }
    pub fn right_click(&mut self, name: &str) {
        let place = self.place(name);
        self.right_click_at(place);
    }
    /// An item of the open menu
    pub fn choose(&mut self, label: &str) {
        self.click(&format!("item {label}"));
    }
    pub fn drag(&mut self, from: Place, by: Place) {
        self.drag_with(from, by, Modifiers::default());
    }
    pub fn drag_with(&mut self, from: Place, by: Place, modifiers: Modifiers) {
        self.hold(from, by, modifiers);
        self.up((from.0 + by.0, from.1 + by.1), MouseButton::Left, 1);
    }
    /// A drag that is not let go
    pub fn hold(&mut self, from: Place, by: Place, modifiers: Modifiers) {
        self.hover(from);
        self.down(from, MouseButton::Left, 1);
        for i in 1..=5 {
            let part = f64::from(i) / 5.0;
            self.send(MouseMoveEvent { position: at((from.0 + by.0 * part, from.1 + by.1 * part)), pressed_button: Some(MouseButton::Left), modifiers });
        }
    }
    pub fn move_held(&mut self, place: Place) {
        self.send(MouseMoveEvent { position: at(place), pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() });
    }
    pub fn key(&mut self, key: &str) {
        let stroke = Keystroke::parse(key.to_string().leak()).unwrap();
        self.cx.update_window(self.window, |_, window, cx| window.dispatch_keystroke(stroke, cx)).unwrap();
        self.settle();
    }
    pub fn keys(&mut self, key: &str, times: usize) {
        (0..times).for_each(|_| self.key(key));
    }
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.key(if c == ' ' { "space".into() } else { c.to_string() }.as_str());
        }
    }
    /// Types into the search box, instead of what was there
    pub fn search(&mut self, words: &str) {
        self.key("cmd-f");
        self.key("backspace");
        self.type_text(words);
    }
    pub fn add(&mut self, words: &str) {
        let before = self.mix().clips.len();
        self.search(words);
        self.with(|p, cx| p.set_offer_after(mix_planner::planner::OfferAfter::Last, cx));
        self.key("enter");
        self.key("escape");
        assert_eq!(self.mix().clips.len(), before + 1, "{words}");
    }

    /* ---------- places on the timeline ---------- */

    pub fn on_timeline(&mut self, second: f64, y: f64) -> Place {
        self.with(|p, _| (f64::from(p.view.origin.x) + p.view.x_of(second), f64::from(p.view.origin.y) + y))
    }
    fn lane(&mut self, j: usize) -> (f64, f64) {
        let lane = self.with(|p, _| (p.view.height - 56.0) / 2.0);
        (24.0 + if j % 2 == 1 { lane + 20.0 } else { 0.0 }, lane)
    }
    /// A place in clip j: 0..1 of its length, and pixels under its top
    pub fn in_clip(&mut self, j: usize, share: f64, down: f64) -> Place {
        let clip = self.mix().clips[j].clone();
        let top = self.lane(j).0;
        self.on_timeline(clip.start + share * (clip.end - clip.start), top + down)
    }
    /// Makes the transition into clip j so many bars long
    pub fn overlap(&mut self, j: usize, bars: f64) {
        self.with(|p, cx| {
            p.mix.set_overlap(j, bars);
            p.changed(cx);
        });
        self.settle();
    }
    pub fn edge(&mut self, j: usize, edge: Edge) -> Place {
        let (x, y) = self.in_clip(j, if edge == Edge::Start { 0.0 } else { 1.0 }, 60.0);
        (if edge == Edge::Start { x + 4.0 } else { x - 4.0 }, y)
    }
    pub fn swap(&mut self, j: usize) -> Place {
        let second = self.mix().swap_second(j);
        let (top, lane) = self.lane(0);
        self.on_timeline(second, top + lane + 10.0)
    }
    /// The handle of a level of the shown band in the transition into clip j, and the pixels from silence to full
    pub fn level(&mut self, j: usize, name: LevelName) -> (Place, f64) {
        let mix = self.mix();
        let clip = &mix.clips[j];
        let second = match name {
            LevelName::InFrom => clip.start,
            LevelName::OutTo => clip.start + mix.overlap_seconds(clip),
            _ => mix.swap_second(j),
        };
        let level = self.with(|p, _| if let mix_planner::planner::Shown::Band(band) = p.shown { p.mix.clips[j].levels[band as usize].get(name) } else { 0.0 });
        let (top, lane) = self.lane(if name.is_incoming() { j } else { j - 1 });
        let room = lane - 47.0;
        // Beside the line the two handles at the swap stand on
        (self.on_timeline(second, top + 40.0 + (1.0 - level) * room), room)
    }
    /// A button in the title line of clip j, as the pointer finds it
    pub fn clip_button(&mut self, j: usize, from_right: usize) -> Place {
        let (x, y) = self.in_clip(j, 1.0, 10.0);
        let right = self.with(|p, _| f64::from(p.view.origin.x) + p.view.width);
        (x.min(right) - 12.0 - 10.0 - 23.0 * from_right as f64, y)
    }
    pub fn zoom_to(&mut self, scale: f64, second: f64) {
        self.with(|p, cx| {
            p.view.scale = scale;
            p.view.scroll = (second * scale - 200.0).max(0.0);
            cx.notify();
        });
        self.settle();
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        if !self.data.as_os_str().is_empty() {
            let _ = std::fs::remove_dir_all(&self.data);
        }
    }
}
