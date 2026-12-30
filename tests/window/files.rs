use crate::desk::Desk;
use crate::editing::same;
use mix_planner::export::Format;
use mix_planner::planner::Progress;

pub const ALL: &[(&str, fn())] = &[
    ("steps", steps),
    ("as-left", as_left),
    ("naming", naming),
    ("export", export),
    ("auto-export", auto_export),
    ("mp3", mp3),
    ("crash", crash),
    ("feedback", feedback),
];
const NAME: &str = "qa <b>set</b>";

/// Undo and redo outlive closing the app
fn steps() {
    let mut desk = Desk::new("steps");
    assert!(desk.with(|p, _| !p.papers.can_undo()));
    let mut desk = {
        desk.add("rave angel");
        desk.add("nifra - madness");
        desk.add("rave till my grave");
        desk
    };
    let mix = desk.mix();
    let place = desk.clip_button(1, 5);
    desk.click_at(place);
    desk.overlap(1, 16.0);
    desk.key("n");
    let last = desk.mix();
    assert!(!same(&last, &mix));
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &last) && desk.with(|p, _| p.papers.can_undo() && !p.papers.can_redo()));
    (0..3).for_each(|_| desk.click("undo"));
    assert!(same(&desk.mix(), &mix), "also the 32 grid");
    let mut desk = desk.reopen();
    assert!(same(&desk.mix(), &mix));
    (0..3).for_each(|_| desk.click("redo"));
    assert!(same(&desk.mix(), &last));
    assert_eq!(desk.with(|p, _| (p.list.maybe, p.papers.can_redo())), (1, false));
}

/// A mix opens the way it was left
fn as_left() {
    let mut desk = Desk::with_set("as-left", 4);
    desk.click("tempo line");
    desk.click("EXACT");
    desk.click("ANY");
    desk.click("zoom in");
    desk.click("zoom in");
    desk.with(|p, cx| {
        let second = p.mix.clips[2].start + 10.0;
        p.seek(second, false, cx);
        p.view.reveal(second);
    });
    desk.search("love");
    let look = |desk: &mut Desk| desk.with(|p, _| (p.view.scale, p.view.scroll, p.head, p.shown, p.list.filters.clone(), p.list.key_choice));
    let left = look(&mut desk);
    assert!(left.1 > 500.0);
    // It is kept by itself: the app may be quit without a word
    desk.skip(1.5);
    let mut desk = desk.reopen();
    assert_eq!(look(&mut desk), left);
    desk.with(|p, cx| p.new_mix(cx));
    assert!(desk.mix().clips.is_empty());
    desk.click("mixes");
    desk.shot("mixes");
}

fn naming() {
    let mut desk = Desk::with_set("naming", 2);
    desk.key("cmd-s");
    desk.type_text(NAME);
    desk.shot("naming");
    desk.key("enter");
    assert_eq!(desk.with(|p, _| (p.papers.name().to_string(), p.message.clone())), (NAME.into(), format!("Saved as “{NAME}”")));
    assert_eq!(desk.files("mixes"), 1);
    let mix = desk.mix();
    let mut desk = desk.reopen();
    assert!(desk.with(|p, _| p.papers.name() == NAME) && same(&desk.mix(), &mix));

    desk.click("mixes");
    desk.choose("New mix");
    assert!(desk.with(|p, _| p.papers.is_untitled()) && desk.mix().clips.is_empty());
    desk.click("mixes");
    desk.choose(NAME);
    assert_eq!(desk.mix().clips.len(), 2);
    desk.click("mixes");
    desk.choose("Duplicate");
    assert_eq!(desk.with(|p, _| p.papers.name().to_string()), format!("{NAME} copy"));
    assert_eq!(desk.files("mixes"), 2);
    desk.click("mixes");
    desk.choose("Delete this mix");
    desk.click("mixes");
    desk.with(|p, _| p.menu = None);
    desk.click("mixes");
    desk.choose("Delete this mix");
    desk.choose(&format!("Click again to delete “{NAME} copy”"));
    assert!(desk.mix().clips.is_empty());
    assert_eq!((desk.files("mixes"), desk.files("mixes/deleted")), (1, 1));
}

fn export() {
    let mut desk = Desk::with_set("export", 3);
    desk.click("mixes");
    for format in Format::ALL {
        assert!(desk.find(&format!("item {}…", format.label())).is_some());
    }
    desk.key("escape");
    let path = desk.data.join("set.xml");
    let to = path.clone();
    desk.with(|p, cx| p.export(mix_planner::export::Format::Rekordbox, to, cx));
    desk.until("writing", |p| p.message.contains("Exported to set.xml"));
    let xml = std::fs::read_to_string(path).unwrap();
    assert_eq!(xml.matches("<TRACK Key=").count(), 3);
    // Every track is where the file says
    for place in xml.split("Location=\"file://localhost").skip(1) {
        let place = place.split('"').next().unwrap().replace("&amp;", "&");
        let mut bytes = Vec::new();
        let mut rest = place.bytes();
        while let Some(b) = rest.next() {
            let code: Vec<u8> = if b == b'%' { rest.by_ref().take(2).collect() } else { Vec::new() };
            bytes.push(if code.is_empty() { b } else { u8::from_str_radix(std::str::from_utf8(&code).unwrap(), 16).unwrap() });
        }
        assert!(std::path::Path::new(std::str::from_utf8(&bytes).unwrap()).exists(), "{place}");
    }
}

/// The files of the folder follow the mix, at most once a minute
fn auto_export() {
    let mut desk = Desk::with_set("auto-export", 2);
    let folder = desk.data.join("exports");
    std::fs::create_dir_all(&folder).unwrap();
    // Not ours: it is left alone
    std::fs::write(folder.join("set.xml"), "mine").unwrap();
    let names = || {
        let mut names: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|f| f.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    let tracks = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap().matches("#EXTINF").count();
    let done = |p: &mix_planner::planner::Planner| matches!(p.exporting.progress(), Progress::Done { .. });
    for format in Format::ALL.into_iter().filter(|f| *f != Format::Serato) {
        desk.with(|p, cx| p.toggle_export_format(format, cx));
    }
    let to = folder.clone();
    desk.with(|p, cx| p.use_export_folder(&to, true, cx));
    desk.settle();
    assert_eq!(names(), ["set.xml"], "a mix without a name is not exported by itself");
    desk.shot("export-unnamed");
    desk.with(|p, cx| p.rename("set", cx));
    desk.skip(1.0);
    assert!(desk.with(|p, _| matches!(p.exporting.progress(), Progress::Waiting(_))));
    desk.click("export now");
    desk.until("exporting", done);
    assert_eq!(names(), ["set 2.xml", "set.m3u8", "set.xml"]);

    desk.add("rave till my grave");
    for _ in 0..20 {
        desk.skip(1.0);
    }
    desk.shot("export-waiting");
    assert_eq!(tracks("set.m3u8"), 2, "not yet");
    for _ in 0..45 {
        desk.skip(1.0);
    }
    desk.until("the minute", done);
    assert_eq!(tracks("set.m3u8"), 3);

    // Quit before the minute was over: it goes on the next time
    desk.key("cmd-z");
    let mut desk = desk.reopen();
    assert_eq!(tracks("set.m3u8"), 3);
    assert!(desk.with(|p, _| matches!(p.exporting.progress(), Progress::Waiting(_))));

    // Under a new name the old files go; leaving the mix does not wait for the minute
    desk.with(|p, cx| p.rename("other", cx));
    desk.with(|p, cx| p.new_mix(cx));
    for _ in 0..100 {
        desk.wait(0.02);
    }
    assert_eq!(names(), ["other.m3u8", "other.xml", "set.xml"]);
    assert_eq!((tracks("other.m3u8"), std::fs::read_to_string(folder.join("set.xml")).unwrap()), (2, "mine".into()));

    desk.click("export");
    desk.shot("export-menu");
    desk.choose("Playlist for Serato");
    desk.key("escape");
    desk.click("auto export");
    let mut desk = desk.reopen();
    let set = desk.with(|p, _| p.exporting.set.clone());
    assert!(!set.auto && set.formats.len() == 3 && set.folder == Some(folder.to_string_lossy().into()), "{set:?}");
    // Not one of the two in the mix: a library with one version of it has nothing more to add
    desk.add("rave till my grave");
    desk.skip(1.0);
    assert!(desk.with(|p, _| p.exporting.progress() == Progress::Idle));
}

/// The whole mix as it is heard, in one file
fn mp3() {
    let mut desk = Desk::with_set("mp3", 2);
    let folder = desk.data.join("exports");
    std::fs::create_dir_all(&folder).unwrap();
    desk.with(|p, cx| p.rename("Žemė & set", cx));
    let to = folder.clone();
    desk.with(|p, cx| p.use_export_folder(&to, false, cx));
    let mut seen = std::collections::BTreeSet::new();
    let began = std::time::Instant::now();
    while !desk.with(|p, _| matches!(p.exporting.progress(), Progress::Done { .. })) {
        if let Progress::Writing(percent) = desk.with(|p, _| p.exporting.progress()) {
            if percent > 30 && seen.range(30..).next().is_none() {
                desk.shot("export-writing");
            }
            seen.insert(percent);
        }
        assert!(began.elapsed().as_secs() < 150, "{:?}", desk.with(|p, _| p.exporting.progress()));
        desk.wait(0.05);
    }
    desk.shot("export-done");
    assert!(seen.len() > 3, "{seen:?}");
    let path = folder.join("Žemė & set.mp3");
    let made = mix_planner::music::audio::decode(&path).unwrap();
    let mix = desk.mix();
    let seconds = mix.to_clock(mix.total());
    eprint!("{seconds:.0} s of music in {:.1} s  ", began.elapsed().as_secs_f64());
    assert!((made.seconds() - seconds).abs() < 0.2, "{} instead of {seconds}", made.seconds());
    // The same as what is played, but for what the MP3 leaves out. A decoder may begin a little later
    let score = mix_planner::score::Score::new(&mix).parts();
    let mut heard = Vec::new();
    mix_planner::play::record(score, |sound, _| {
        heard.extend(sound.iter().map(|x| x * mix_planner::mp3::LEVEL));
        Ok(())
    })
    .unwrap();
    let from = (mix.to_clock(mix.clips[1].start) * 44_100.0) as usize;
    let of = |sound: &[f32], late: usize| sound[(from + late) * 2..][..88_200].to_vec();
    let far = |late: usize| -> f64 {
        let (a, b) = (of(&heard, 0), of(&made.data, late));
        a.iter().zip(&b).map(|(a, b)| f64::from(a - b).powi(2)).sum::<f64>() / a.iter().map(|a| f64::from(*a).powi(2)).sum::<f64>()
    };
    let (best, late) = (0..2400).map(|l| (far(l), l)).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    assert!(best < 0.01, "{best} at {late}");
    let names: Vec<_> = std::fs::read_dir(&folder).unwrap().flatten().map(|f| f.file_name()).collect();
    assert_eq!(names.len(), 1, "{names:?}");
}

/// Takes the place of the form everything is sent to, and gives what came
fn receiver(last_words: &'static str) -> std::thread::JoinHandle<String> {
    use std::io::{Read, Write};
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    std::env::set_var("MIXPLANNER_REPORTS", format!("http://{}/", server.local_addr().unwrap()));
    std::thread::spawn(move || {
        let (mut stream, _) = server.accept().unwrap();
        let mut got = String::new();
        let mut piece = [0; 4096];
        while !got.contains(last_words) {
            let n = stream.read(&mut piece).unwrap();
            assert!(n > 0, "{got}");
            got += &String::from_utf8_lossy(&piece[..n]).replace("%20", " ").replace('+', " ").replace("%0A", "\n").replace("%40", "@").replace("%3A", ":");
        }
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n").unwrap();
        got
    })
}
fn sent(desk: &mut Desk) {
    desk.click("letter send");
    for _ in 0..200 {
        desk.wait(0.05);
        if desk.find("letter close").is_some() {
            return;
        }
    }
    panic!("not sent");
}

/// After a crash the report is offered once, and goes out only when asked to
fn crash() {
    let post = receiver("the end");
    let desk = Desk::with_set("crash", 1);
    let report = "Mix Planner 1.0.0, macOS 15.6, aarch64\nsrc/play/mixer.rs:120: index out of bounds\n  mix_planner::play::mixer::Mixer::render\n  the end";
    std::fs::write(desk.data.join("crash-before.txt"), report).unwrap();
    let mut desk = desk.reopen();
    assert!(desk.find("letter").is_some());
    // The keys belong to the question
    desk.type_text("moved a track");
    assert!(desk.with(|p, _| !p.sound.is_active()) && desk.mix().clips.len() == 1);
    desk.shot("crash");
    desk.click("letter show");
    desk.shot("crash-shown");
    sent(&mut desk);
    let got = post.join().unwrap();
    assert!(got.starts_with("POST") && got.contains("moved") && got.contains("mixer.rs"), "{got}");
    assert!(!desk.data.join("crash-before.txt").exists());
    desk.shot("crash-sent");
    desk.key("enter");
    assert!(desk.find("letter").is_none());
    desk.key("space");
    assert!(desk.with(|p, _| p.sound.is_playing()));
    let mut desk = desk.reopen();
    assert!(desk.find("letter").is_none(), "asked once");
}

fn feedback() {
    let post = receiver(std::env::consts::ARCH);
    let mut desk = Desk::with_set("feedback", 1);
    desk.click("feedback");
    desk.type_text("away");
    desk.key("escape");
    assert!(desk.find("letter").is_none());
    desk.click("feedback");
    // Nothing is written yet: nothing is sent
    desk.click("letter send");
    assert!(desk.find("letter send").is_some());
    let long = "this line is so long that it has to go on in the next row of the field and even a little further than that";
    desk.type_text(long);
    desk.key("enter");
    desk.type_text("second");
    desk.key("up");
    desk.key("up");
    desk.key("cmd-left");
    desk.type_text("first ");
    desk.key("tab");
    desk.type_text("dj@example.com");
    desk.shot("feedback");
    assert!(desk.mix().clips.len() == 1 && desk.with(|p, _| !p.sound.is_active()), "the keys belong to the letter");
    sent(&mut desk);
    let got = post.join().unwrap();
    assert!(got.contains(&format!("first {long}\nsecond")) && got.contains("Answer to: dj@example.com") && got.contains("Mix Planner"), "{got}");
    desk.shot("feedback-sent");
    desk.click("letter close");
    desk.key("space");
    assert!(desk.find("letter").is_none() && desk.with(|p, _| p.sound.is_playing()));
}
