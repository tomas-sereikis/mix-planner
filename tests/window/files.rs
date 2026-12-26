use crate::desk::Desk;
use crate::editing::same;

pub const ALL: &[(&str, fn())] = &[("steps", steps), ("as-left", as_left), ("naming", naming), ("export", export)];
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
    let place = desk.clip_button(1, 4);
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
    for software in ["rekordbox", "Serato", "Traktor and others"] {
        assert!(desk.find(&format!("item Export for {software}…")).is_some());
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
