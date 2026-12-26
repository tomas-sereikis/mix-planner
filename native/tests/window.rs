//! The whole window without a screen: the mouse and keys go in, state and pictures come out. Sound is silent.
//! It works on a copy of the user's newest mix. Without the usual harness, for macOS wants its text system made on the
//! main thread. `cargo test --test window -- edits` runs one of them.
use gpui::{
    point, px, size, AnyWindowHandle, Entity, HeadlessAppContext, InputEvent, Keystroke, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PinchEvent, ScrollDelta, ScrollEvent,
};
use gpui::{AppContext, KeyDownEvent};
use mix_planner::api::Api;
use mix_planner::play::Kind;
use mix_planner_native::backend::Backend;
use mix_planner_native::planner::Planner;
use mix_planner_native::screen::Screen;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const BAR: f64 = 40.0;

struct Desk {
    cx: HeadlessAppContext,
    window: AnyWindowHandle,
    planner: Entity<Planner>,
    data: PathBuf,
}
impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.data);
    }
}

impl Desk {
    fn new(name: &str) -> Self {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        let own = home.join("Library/Application Support/com.tomassereikis.mixplanner");
        let data = std::env::temp_dir().join(format!("mix-planner-window-{name}-{}", std::process::id()));
        std::fs::create_dir_all(data.join("mixes")).unwrap();
        for file in std::fs::read_dir(own.join("mixes")).unwrap().flatten().filter(|f| f.path().is_file()) {
            std::fs::copy(file.path(), data.join("mixes").join(file.file_name())).unwrap();
        }
        let api = Api::new(home.clone(), data.clone(), home.join("Library/Caches/com.tomassereikis.mixplanner"), Kind::Pretend).unwrap();
        let text = gpui_platform::current_platform(true).text_system();
        let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), gpui_platform::current_headless_renderer);
        cx.allow_parking();
        let kept = data.join("views.json");
        let mut planner = None;
        let window = cx
            .open_window(size(px(1512.0), px(420.0)), |window, cx| {
                let screen = cx.new(|cx| Screen::new(Backend::new(api), kept, window, cx));
                planner = Some(screen.read(cx).planner().clone());
                screen
            })
            .unwrap();
        let mut desk = Self { cx, window: window.into(), planner: planner.unwrap(), data };
        desk.settle();
        desk.with(|p, cx| p.fit(cx));
        desk.settle();
        desk
    }
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.frame();
    }
    fn frame(&mut self) {
        self.cx.update_window(self.window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
    }
    fn with<R>(&mut self, act: impl FnOnce(&mut Planner, &mut gpui::Context<Planner>) -> R) -> R {
        let planner = self.planner.clone();
        self.cx.update(|cx| planner.update(cx, act))
    }
    fn send(&mut self, event: impl InputEvent) {
        self.cx.update_window(self.window, |_, window, cx| window.dispatch_event(event.to_platform_input(), cx)).unwrap();
        self.settle();
    }
    fn shot(&mut self, name: &str) {
        self.frame();
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/pictures");
        std::fs::create_dir_all(&folder).unwrap();
        self.cx.capture_screenshot(self.window).unwrap().save(folder.join(format!("{name}.png"))).unwrap();
    }
    fn hover(&mut self, (x, y): (f64, f64)) {
        self.send(MouseMoveEvent { position: at(x, y), pressed_button: None, modifiers: Modifiers::default() });
    }
    fn press(&mut self, (x, y): (f64, f64), clicks: usize) {
        self.hover((x, y));
        self.send(MouseDownEvent { button: MouseButton::Left, position: at(x, y), modifiers: Modifiers::default(), click_count: clicks, first_mouse: false });
    }
    fn release(&mut self, (x, y): (f64, f64), clicks: usize) {
        self.send(MouseUpEvent { button: MouseButton::Left, position: at(x, y), modifiers: Modifiers::default(), click_count: clicks });
    }
    fn click(&mut self, place: (f64, f64)) {
        self.press(place, 1);
        self.release(place, 1);
    }
    fn drag(&mut self, from: (f64, f64), by: (f64, f64)) {
        self.press(from, 1);
        for i in 1..=5 {
            let part = f64::from(i) / 5.0;
            let position = at(from.0 + by.0 * part, from.1 + by.1 * part);
            self.send(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() });
        }
        self.release((from.0 + by.0, from.1 + by.1), 1);
    }
    fn key(&mut self, key: &'static str) {
        self.send(KeyDownEvent { keystroke: Keystroke::parse(key).unwrap(), is_held: false, prefer_character_input: false });
    }
    /// A place in clip j: seconds after its start, and pixels under its top
    fn in_clip(&mut self, j: usize, seconds: f64, down: f64) -> (f64, f64) {
        self.with(|p, _| {
            let lane = (p.view.height - 56.0) / 2.0;
            (p.view.x_of(p.mix.clips[j].start + seconds), 24.0 + if j % 2 == 1 { lane + 20.0 } else { 0.0 } + down)
        })
    }
}
fn at(x: f64, y: f64) -> gpui::Point<gpui::Pixels> {
    point(px(x as f32), px((y + BAR) as f32))
}

fn edits_with_the_mouse() {
    let mut desk = Desk::new("edits");
    desk.shot("whole");
    let (mix, waves) = desk.with(|p, _| (p.mix.clone(), p.waves.len()));
    assert!(mix.clips.len() > 2 && waves > 2, "{} clips, {waves} waveforms, {}", mix.clips.len(), desk.with(|p, _| p.message.clone()));

    // A click selects and moves the playhead
    let second = mix.clips[2].start + 0.6 * (mix.clips[2].end - mix.clips[2].start);
    let place = desk.in_clip(2, second - mix.clips[2].start, 60.0);
    desk.click(place);
    let (head, selected) = desk.with(|p, _| (p.head, p.selected));
    assert!((head - second).abs() < 1.5 && selected == 2, "playhead {head} for {second}, selected {selected}");

    // Zoomed to the second transition
    let (start, swap) = (mix.clips[1].start, mix.swap_second(1));
    desk.with(|p, cx| {
        p.view.scale = 14.0;
        p.view.scroll = start * 14.0 - 300.0;
        cx.notify();
    });
    desk.settle();
    desk.shot("transition");

    // The whole track slides, and comes back with undo
    let place = desk.in_clip(1, 70.0, 60.0);
    let bar = mix.bar();
    desk.drag(place, (bar * 8.0 * 14.0, 0.0));
    let after = desk.with(|p, _| p.mix.clone());
    assert!((after.clips[1].overlap - (mix.clips[1].overlap - 8.0)).abs() <= 1.0, "overlap {} after {}", after.clips[1].overlap, mix.clips[1].overlap);
    desk.key("cmd-z");
    assert!(desk.with(|p, _| p.mix == mix), "undo");
    desk.key("cmd-shift-z");
    assert!(desk.with(|p, _| p.mix == after), "redo");
    desk.key("cmd-z");

    // The bass swap, on 4 beats
    let place = desk.in_clip(1, swap - start, 5.0);
    desk.drag(place, (bar * 4.0 * 14.0, 0.0));
    let moved = desk.with(|p, _| p.mix.swap_second(1));
    assert!((moved - swap - bar * 4.0).abs() < bar, "swap moved by {}", moved - swap);
    desk.key("cmd-z");

    // The start is cut and the sound stays under the pointer
    let place = desk.in_clip(1, 0.3, 60.0);
    desk.drag(place, (bar * 4.0 * 14.0, 0.0));
    let cut = desk.with(|p, _| p.mix.clips[1].clone());
    assert!(cut.trimmed && cut.from > mix.clips[1].from + 5.0, "from {} to {}", mix.clips[1].from, cut.from);
    desk.key("cmd-z");

    // Where the volume of the incoming track starts
    let lane = desk.with(|p, _| (p.view.height - 56.0) / 2.0);
    let place = desk.in_clip(1, 0.0, lane - 7.0);
    desk.drag(place, (0.0, -60.0));
    let level = desk.with(|p, _| p.mix.clips[1].levels[3].in_from);
    assert!(level > 0.2, "level {level}");
    desk.shot("level");
    desk.key("cmd-z");
    assert!(desk.with(|p, _| p.mix == mix), "all is as it was");

    // The tempo line
    desk.with(|p, cx| p.show(mix_planner_native::planner::Shown::Tempo, cx));
    desk.settle();
    let middle = desk.with(|p, _| p.view.height / 2.0 - 6.0);
    let y = (middle - 60.0..middle + 60.0).step_by_pixel().find(|&y| desk.with(|p, _| p.is_on_tempo_line(700.0, y))).unwrap();
    desk.drag((700.0, y), (0.0, -40.0));
    desk.shot("tempo");
    let points = desk.with(|p, _| p.mix.tempo_points().to_vec());
    assert!(points.iter().any(|p| p.point.bpm > mix.bpm() + 3.0), "{points:?}");
    desk.key("cmd-z");

    // Buttons under the pointer
    let place = desk.in_clip(1, 60.0, 10.0);
    desk.with(|p, cx| p.show(mix_planner_native::planner::Shown::Band(mix_planner_native::model::Band::Low), cx));
    desk.hover(place);
    desk.shot("buttons");
}

/// The other mix is opened from the menu, and the first one is found again as it was left
fn mixes_and_views() {
    let mut desk = Desk::new("menu");
    let first = desk.with(|p, _| p.file.id.clone());
    desk.with(|p, cx| {
        p.view.scale = 33.0;
        p.view.scroll = 4000.0;
        cx.notify();
    });
    let row = |i: usize| (60.0, 18.0 + i as f64 * 31.0);
    desk.click((60.0, -20.0));
    desk.shot("menu");
    let other = desk.with(|p, _| p.mixes.iter().position(|m| m.id != p.file.id)).expect("a second mix");
    desk.click(row(other));
    assert_ne!(desk.with(|p, _| p.file.id.clone()), first);
    desk.shot("other");
    let back = desk.with(|p, _| p.mixes.iter().position(|m| m.id == first)).unwrap();
    desk.click((60.0, -20.0));
    desk.click(row(back));
    let (id, scale, scroll, open) = desk.with(|p, _| (p.file.id.clone(), p.view.scale, p.view.scroll, p.menu_open));
    assert_eq!((id, scale, scroll, open), (first, 33.0, 4000.0, false));
    // The view is not a part of the mix: nothing was edited
    assert!(!desk.with(|p, _| p.can_undo()));
}

trait StepByPixel {
    fn step_by_pixel(self) -> Box<dyn Iterator<Item = f64>>;
}
impl StepByPixel for std::ops::Range<f64> {
    fn step_by_pixel(self) -> Box<dyn Iterator<Item = f64>> {
        let (from, to) = (self.start as i64, self.end as i64);
        Box::new((from..to).map(|y| y as f64))
    }
}

fn zoom_scroll_and_speed() {
    let mut desk = Desk::new("zoom");
    let before = desk.with(|p, _| (p.view.scale, p.view.second_at(600.0)));
    for _ in 0..12 {
        desk.send(PinchEvent { position: at(600.0, 100.0), delta: 0.15, modifiers: Modifiers::default(), phase: gpui::TouchPhase::Moved });
    }
    let after = desk.with(|p, _| (p.view.scale, p.view.second_at(600.0)));
    assert!(after.0 > before.0 * 5.0 && (after.1 - before.1).abs() < 0.01, "{before:?} {after:?}");
    desk.shot("close");
    let scroll = desk.with(|p, _| p.view.scroll);
    desk.send(ScrollEvent { position: at(600.0, 100.0), delta: ScrollDelta::Pixels(point(px(-120.0), px(0.0))), ..ScrollEvent::default() });
    assert!((desk.with(|p, _| p.view.scroll) - scroll - 120.0).abs() < 0.01);

    // Milliseconds of the processor for a frame, at several zooms
    for scale in [0.5, 2.0, 8.0, 30.0, 120.0] {
        desk.with(|p, cx| {
            p.view.scale = scale;
            p.view.scroll = 0.0;
            cx.notify();
        });
        desk.settle();
        let mut times: Vec<f64> = (0..60)
            .map(|_| {
                desk.with(|p, cx| {
                    p.view.scroll += 3.0;
                    cx.notify();
                });
                let started = Instant::now();
                desk.frame();
                started.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!("{scale:>5} px/s: median {:.2} ms, 95% {:.2} ms", times[30], times[57]);
    }
}

fn plays_and_follows() {
    let mut desk = Desk::new("plays");
    let start = desk.with(|p, _| p.mix.clips[1].start + 5.0);
    desk.with(|p, cx| {
        p.view.scale = 20.0;
        p.head = start;
        p.view.reveal(start);
        cx.notify();
    });
    desk.settle();
    desk.key("space");
    assert!(desk.with(|p, _| p.sound.is_playing()), "{}", desk.with(|p, _| p.message.clone()));
    let from = Instant::now();
    let watch = |desk: &mut Desk, seconds: f64| {
        let until = Instant::now() + Duration::from_secs_f64(seconds);
        while Instant::now() < until {
            std::thread::sleep(Duration::from_millis(16));
            desk.cx.advance_clock(Duration::from_millis(16));
            desk.with(|_, cx| cx.notify());
            desk.settle();
        }
    };
    watch(&mut desk, 3.0);
    let (head, x) = desk.with(|p, _| (p.head, p.view.x_of(p.head)));
    let expected = desk.with(|p, _| p.mix.from_clock(p.mix.to_clock(start))) + from.elapsed().as_secs_f64();
    assert!((head - expected).abs() < 0.15, "playhead {head}, expected {expected}");
    assert!((x - 756.0).abs() < 60.0, "the playhead is at {x}");
    desk.shot("playing");
    // An edit while it plays: the sound goes on
    desk.with(|p, cx| p.set_overlap(8.0, cx));
    desk.settle();
    watch(&mut desk, 1.0);
    assert!(desk.with(|p, _| p.sound.is_playing()));
    desk.key("space");
    assert!(!desk.with(|p, _| p.sound.is_active()));
}

fn main() {
    let wanted = std::env::args().nth(1).filter(|a| !a.starts_with('-'));
    let all: [(&str, fn()); 4] = [("menu", mixes_and_views), ("edits", edits_with_the_mouse), ("zoom", zoom_scroll_and_speed), ("plays", plays_and_follows)];
    for (name, test) in all.into_iter().filter(|(name, _)| wanted.as_ref().is_none_or(|w| w == name)) {
        test();
        println!("{name} ok");
    }
}
