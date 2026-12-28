//! The film and the pictures of the README and the App Store, with the made-up tracks of `demo/music.py`:
//! `demo/film.sh` and `demo/store.sh` run it.
use crate::desk::{Desk, Place};
use gpui::MouseButton;
use image::{imageops, Rgba, RgbaImage};
use mix_planner::model::LevelName;
use std::io::Write;
use std::path::PathBuf;

const RATE: f64 = 20.0;
/// Of the film: what the App Store wants, 1080 high
const SIZE: (u32, u32) = (1774, 1080);
/// The arrow of macOS: how far it reaches to the right in every second line of points
const ARROW: [i32; 17] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 8, 8, 8, 7, 5];

struct Film {
    desk: Desk,
    out: std::fs::File,
    pictures: PathBuf,
    pointer: Place,
}

impl Film {
    fn frame(&mut self) {
        let mut picture = self.desk.picture();
        let (px, py) = (self.pointer.0 as i32 * 2, self.pointer.1 as i32 * 2);
        for (line, &reach) in ARROW.iter().enumerate() {
            for y in 0..2 {
                for x in -2..=reach * 2 + 1 {
                    let edge = x < 1 || x >= reach * 2 - 1 || line == ARROW.len() - 1;
                    dot(&mut picture, px + x, py + line as i32 * 2 + y, edge);
                }
            }
        }
        self.out.write_all(imageops::resize(&picture, SIZE.0, SIZE.1, imageops::FilterType::Triangle).as_raw()).unwrap();
    }
    fn rest(&mut self, seconds: f64) {
        for _ in 0..(seconds * RATE) as usize {
            self.desk.skip(1.0 / RATE);
            self.frame();
        }
    }
    /// The pointer goes there, slower at both ends; `held` while something is carried
    fn go(&mut self, to: Place, held: bool) {
        let from = self.pointer;
        let steps = ((to.0 - from.0).hypot(to.1 - from.1) / 45.0).clamp(6.0, 22.0) as i32;
        for i in 1..=steps {
            let t = f64::from(i) / f64::from(steps);
            let part = t * t * (3.0 - 2.0 * t);
            self.pointer = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
            if held {
                self.desk.move_held(self.pointer);
            } else {
                self.desk.hover(self.pointer);
            }
            self.frame();
        }
    }
    fn click(&mut self, name: &str) {
        let place = self.desk.place(name);
        self.go(place, false);
        self.desk.click_at(place);
        self.rest(0.4);
    }
    fn drag(&mut self, from: Place, by: Place) {
        self.go(from, false);
        self.desk.down(from, MouseButton::Left, 1);
        self.go((from.0 + by.0, from.1 + by.1), true);
        self.rest(0.25);
        self.desk.up(self.pointer, MouseButton::Left, 1);
        self.rest(0.6);
    }
    fn carry(&mut self, row: usize, to: Place) {
        let (x, y) = self.desk.place(&format!("row {row}"));
        let from = (x - 300.0, y);
        self.drag(from, (to.0 - from.0, to.1 - from.1));
    }
    fn shot(&mut self, name: &str) {
        self.desk.picture().save(self.pictures.join(format!("{name}.png"))).unwrap();
    }
}
fn dot(picture: &mut RgbaImage, x: i32, y: i32, edge: bool) {
    if let (Ok(x), Ok(y)) = (u32::try_from(x), u32::try_from(y)) {
        if x < picture.width() && y < picture.height() {
            picture.put_pixel(x, y, if edge { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 255]) });
        }
    }
}

/// `MIXPLANNER_DEMO` is the folder with `My Music` in it; the frames and the pictures are left there
fn open() -> (Desk, PathBuf) {
    let demo = PathBuf::from(std::env::var_os("MIXPLANNER_DEMO").expect("MIXPLANNER_DEMO"));
    let data = demo.join("data");
    let _ = std::fs::remove_dir_all(&data);
    // Its own cache, so nothing of it stays among what is known about the user's tracks
    for kind in ["covers", "waves", "overviews", "sounds", "unknown"] {
        std::fs::create_dir_all(data.join("cache").join(kind)).unwrap();
    }
    let music = demo.join("My Music").to_string_lossy().to_string();
    let settings = serde_json::json!({ "folders": [music], "traktor": "off", "tags": { format!("{music}/Peak"): ["Energy"] } });
    std::fs::write(data.join("settings.json"), settings.to_string()).unwrap();
    let mut desk = Desk::open(data, 1512.0);
    desk.until("the library", |p| p.tracks.len() == 22);
    (desk, demo)
}

/// The pictures for the App Store, one for each thing it is good for
pub fn store() {
    let (mut desk, demo) = open();
    let shot = |desk: &mut Desk, name: &str| {
        desk.wait(1.2);
        desk.picture().save(demo.join(format!("store-{name}.png"))).unwrap();
    };
    for words in ["harbour", "paper boats", "night bus", "copper rain", "static bloom"] {
        desk.add(words);
    }
    desk.key("cmd-s");
    desk.type_text("Friday warehouse");
    desk.key("enter");
    desk.with(|p, cx| {
        let files: Vec<String> = p.tracks.iter().map(|t| t.file.clone()).collect();
        files.iter().zip([4, 5, 3, 0, 4, 5, 4, 0, 3, 5, 4]).for_each(|(file, stars)| p.rate(file, stars, cx));
    });
    desk.search("");
    desk.key("escape");
    desk.click("fit");
    desk.wait(5.0);
    desk.with(|p, cx| p.seek(p.mix.clips[2].start + 60.0, true, cx));
    desk.wait(2.0);
    desk.hover((760.0, 905.0));
    shot(&mut desk, "whole");
    desk.key("space");

    let splitter = desk.place("splitter");
    desk.drag(splitter, (0.0, 130.0));
    let start = desk.mix().clips[3].start;
    desk.overlap(3, 24.0);
    desk.zoom_to(15.0, start - 4.0);
    for (name, down) in [(LevelName::OutLevel, 0.35), (LevelName::InLevel, 0.2)] {
        let (place, room) = desk.level(3, name);
        desk.drag(place, (0.0, down * room));
    }
    desk.with(|p, cx| p.seek(p.mix.clips[3].start + 14.0, false, cx));
    desk.hover((760.0, 905.0));
    shot(&mut desk, "transition");
    let splitter = desk.place("splitter");
    desk.drag(splitter, (0.0, -130.0));
    desk.click("fit");

    let place = desk.clip_button(4, 1);
    desk.click_at(place);
    desk.until("measuring", |p| p.list.alike.as_ref().is_some_and(|a| a.known.len() > 15));
    desk.hover((760.0, 905.0));
    shot(&mut desk, "alike");
    desk.click("alike");

    desk.click("tempo line");
    desk.with(|p, cx| {
        for (j, bpm) in [(1, 126.0), (2, 128.0), (3, 131.0), (4, 129.0)] {
            let point = p.mix.add_tempo(p.mix.clips[j].start + 20.0).unwrap();
            p.mix.set_tempo(point, point.second, bpm);
        }
        p.changed(cx);
    });
    desk.hover((760.0, 905.0));
    shot(&mut desk, "tempo");
    desk.click("tempo line");
    desk.click("mixes");
    let place = desk.place("item Playlist for rekordbox…");
    desk.hover(place);
    shot(&mut desk, "export");
}

pub fn film() {
    let (mut desk, demo) = open();
    desk.add("harbour");
    desk.search("");
    desk.key("escape");
    desk.click("fit");
    desk.wait(4.0);
    let out = std::fs::File::create(demo.join("frames.raw")).unwrap();
    let mut film = Film { desk, out, pictures: demo, pointer: (1100.0, 560.0) };
    film.rest(1.0);
    // Three tracks onto the timeline, each the best that goes after the one before
    for _ in 0..3 {
        film.carry(0, (1380.0, 230.0));
        film.click("fit");
        film.desk.wait(1.0);
        film.rest(0.4);
    }
    film.shot("whole");
    // Into a transition: longer, the bass swapped elsewhere, the volumes
    let start = film.desk.mix().clips[2].start;
    let scale = film.desk.with(|p, _| p.view.scale);
    for i in 1..=14 {
        let t = f64::from(i) / 14.0;
        let now = scale * (9.0 / scale).powf(t);
        film.desk.zoom_to(now, (start - 20.0) * t);
        film.frame();
    }
    film.desk.wait(1.5);
    film.rest(0.5);
    let bar = film.desk.mix().bar();
    let grip = film.desk.in_clip(2, 0.25, 110.0);
    film.drag(grip, (-8.0 * bar * 9.0, 0.0));
    let swap = film.desk.swap(2);
    film.drag(swap, (4.0 * bar * 9.0, 0.0));
    for (name, down) in [(LevelName::OutLevel, 0.45), (LevelName::InLevel, 0.25)] {
        let (place, room) = film.desk.level(2, name);
        film.drag(place, (0.0, down * room));
    }
    film.shot("transition");
    // And listened to
    let head = film.desk.mix().clips[2].start - 1.0;
    film.desk.with(|p, cx| p.seek(head, false, cx));
    film.click("play");
    for _ in 0..(6.0 * RATE) as usize {
        film.desk.wait(1.0 / RATE - 0.02);
        film.frame();
    }
    film.shot("playing");
}
