//! Tracks of the mix whose files cannot be found, or whose tempo is not known yet: they keep their places.
use super::Planner;
use gpui::Context;

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Planner {
    /// Where a file that is not in the library any more is now: the only one with its name, and as long
    pub(super) fn moved_to(&self, file: &str, long: f64) -> Option<String> {
        if self.track(file).is_some() {
            return None;
        }
        let mut same = self.tracks.iter().filter(|t| !t.away && name(&t.file) == name(file) && (t.len - long).abs() < 1.5);
        same.next().filter(|_| same.next().is_none()).map(|t| t.file.clone())
    }
    pub(super) fn mark_gone(&mut self) {
        for j in 0..self.mix.clips.len() {
            let gone = self.track(&self.mix.clips[j].track.file).is_none_or(|t| t.away);
            self.mix.clips[j].track.gone = gone;
        }
    }
    /// The library was read anew, or more tempos are known: what was gone may be back, here or elsewhere
    pub(super) fn meet_library(&mut self, cx: &mut Context<Self>) {
        if !self.mix.clips.iter().any(|c| c.track.is_silent() || self.track(&c.track.file).is_none_or(|t| t.away)) {
            return;
        }
        for j in 0..self.mix.clips.len() {
            let track = self.mix.clips[j].track.clone();
            let moved = self.moved_to(&track.file, track.own(track.len));
            let file = moved.as_ref().unwrap_or(&track.file);
            if let Some(found) = self.playable(file).filter(|_| moved.is_some() || track.guessed) {
                let clip = &mut self.mix.clips[j];
                clip.track = found;
                clip.count_anew(&track, true);
            }
        }
        self.mark_gone();
        self.mix.layout();
        if self.hold.is_none() {
            self.papers.note(&self.mix);
        }
        self.analyse_all(cx);
        self.sound_changed(cx);
        self.tell_gone(cx);
        cx.notify();
    }
    pub(super) fn tell_gone(&mut self, cx: &mut Context<Self>) {
        let titles: Vec<&str> = self.mix.clips.iter().filter(|c| c.track.gone).map(|c| c.track.title.as_str()).collect();
        if titles.is_empty() {
            return;
        }
        let (are, its) = if titles.len() > 1 { ("tracks are", "their places are") } else { ("track is", "its place is") };
        self.say_on(format!("{} {are} missing, {its} kept: {}", titles.len(), titles.join(", ")), cx);
    }
    /// The first track that would leave a hole in the exported mix
    pub(super) fn hole(&self) -> Option<&str> {
        self.mix.clips.iter().find(|c| c.track.is_silent()).map(|c| c.track.title.as_str())
    }
}
