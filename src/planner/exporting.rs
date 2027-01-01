//! The mix as files: saved once where the user says, or kept up to date in a folder by itself.
use super::Planner;
use crate::app_menu;
use crate::backend::{Backend, Export, Work};
use crate::export::{self, Format};
use crate::model::Mix;
use gpui::{Context, Task};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Changes go out together, no more often than this
pub const EVERY: u32 = 60;
const LOOK_EVERY: Duration = Duration::from_millis(100);
const FRESH: Duration = Duration::from_secs(4);

/// How far it is
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// Nothing was exported yet, or it was changed since
    Idle,
    /// Changed, and so many seconds have passed of those it waits for more
    Waiting(u32),
    /// Percent
    Writing(u32),
    /// `fresh`: only just now
    Done {
        fresh: bool,
    },
    Failed(String),
}
/// A mix to be written as it was when that was asked for
struct Job {
    id: String,
    name: String,
    mix: Mix,
    /// One file; none: all that is chosen, into the folder
    file: Option<(Format, PathBuf)>,
    /// Asked for by hand: also said when it went well
    tell: bool,
}
impl Job {
    fn is_same_kind(&self, other: &Self) -> bool {
        self.id == other.id && self.file == other.file
    }
    fn run(&self, backend: &Backend, work: &Work) -> Result<(), String> {
        match &self.file {
            Some((format, path)) => backend.export_file(*format, path, &self.name, &self.mix, work),
            None => backend.export_mix(&self.id, &self.name, &self.mix, work),
        }
    }
}
pub struct Exporting {
    /// The same as in the settings
    pub set: Export,
    /// How the last one ended
    ended: Progress,
    /// Seconds since the first change that was not exported
    waiting: Option<(u32, Task<()>)>,
    running: Option<(Arc<Job>, Arc<Work>)>,
    /// One after another
    next: Vec<Job>,
}
impl Exporting {
    pub fn new(set: Export) -> Self {
        Self { set, ended: Progress::Idle, waiting: None, running: None, next: Vec::new() }
    }
    pub fn progress(&self) -> Progress {
        match (&self.running, &self.waiting) {
            (Some((_, work)), _) => Progress::Writing(work.percent()),
            (_, Some((passed, _))) => Progress::Waiting(*passed),
            _ => self.ended.clone(),
        }
    }
    /// 0..1 of what is going on; none: nothing is
    pub fn share(&self) -> Option<f32> {
        match self.progress() {
            Progress::Waiting(passed) => Some(passed as f32 / EVERY as f32),
            Progress::Writing(percent) => Some(percent as f32 / 100.0),
            _ => None,
        }
    }
    /// Its name alone
    pub fn folder_name(&self) -> Option<String> {
        self.set.folder.as_ref().map(|f| PathBuf::from(f).file_name().map_or_else(|| f.clone(), |n| n.to_string_lossy().into()))
    }
}

impl Planner {
    pub fn ask_where_to_export(&mut self, format: Format, cx: &mut Context<Self>) {
        let (folder, name) = (export::folder(self.backend.home(), format), export::file_name(self.papers.name(), format));
        let asked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(path))) = asked.await {
                let _ = this.update(cx, |me, cx| me.export(format, path, cx));
            }
        })
        .detach();
    }
    pub fn export(&mut self, format: Format, path: PathBuf, cx: &mut Context<Self>) {
        self.enqueue(Some((format, path)), true, cx);
    }
    fn enqueue(&mut self, file: Option<(Format, PathBuf)>, tell: bool, cx: &mut Context<Self>) {
        // It has an id once it was saved
        self.flush();
        let Some(id) = self.papers.id.clone() else { return };
        if file.is_none() {
            self.exporting.waiting = None;
        }
        let job = Job { id, name: self.papers.name().into(), mix: self.mix.clone(), file, tell };
        // What was made of the same mix so far is of no use when it is asked for anew
        if let Some((_, work)) = self.exporting.running.as_ref().filter(|(running, _)| tell && running.is_same_kind(&job)) {
            work.give_up();
        }
        self.exporting.next.retain(|waiting| !waiting.is_same_kind(&job));
        self.exporting.next.push(job);
        self.run_next(cx);
    }
    fn run_next(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.exporting.running.is_some() || self.exporting.next.is_empty() {
            return;
        }
        let (job, work) = (Arc::new(self.exporting.next.remove(0)), Arc::<Work>::default());
        self.exporting.running = Some((job.clone(), work.clone()));
        let backend = self.backend.clone();
        // It takes long: on a thread of its own
        let making = std::thread::spawn({
            let (job, work) = (job.clone(), work.clone());
            move || job.run(&backend, &work)
        });
        cx.spawn(async move |this, cx| {
            while !making.is_finished() {
                cx.background_executor().timer(LOOK_EVERY).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    return;
                }
            }
            let made = making.join().unwrap_or_else(|_| Err("The mix could not be exported".into()));
            let _ = this.update(cx, |me, cx| {
                me.exporting.running = None;
                if !work.is_given_up() {
                    me.ended(&job, made, cx);
                }
                me.run_next(cx);
            });
            cx.background_executor().timer(FRESH).await;
            let _ = this.update(cx, |me, cx| {
                if me.exporting.ended == (Progress::Done { fresh: true }) {
                    me.exporting.ended = Progress::Done { fresh: false };
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn ended(&mut self, job: &Job, made: Result<(), String>, cx: &mut Context<Self>) {
        let is_open = self.papers.id.as_ref() == Some(&job.id);
        match made {
            Err(why) => {
                self.exporting.ended = Progress::Failed(why.clone());
                self.say(why, cx);
            }
            Ok(()) => {
                if is_open {
                    self.exporting.ended = Progress::Done { fresh: true };
                }
                if job.tell {
                    let to = job.file.as_ref().map(|(_, path)| path.file_name().unwrap_or_default().to_string_lossy().into_owned());
                    self.say(format!("Exported to {}", to.or(self.exporting.folder_name()).unwrap_or_default()), cx);
                }
            }
        }
    }

    /* ---------- into the folder ---------- */

    pub fn export_now(&mut self, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return self.say("There is nothing in the mix to export", cx);
        }
        if self.exporting.set.formats.is_empty() {
            return self.say("Choose what to export first", cx);
        }
        if let Some(title) = self.hole().map(String::from) {
            return self.say(format!("{title} is missing: the mix would have a hole. Put the file back, or remove the track"), cx);
        }
        if !self.is_analysed() {
            return self.say("The tracks are still being analysed, try again in a moment", cx);
        }
        if self.exporting.set.folder.is_none() || !self.backend.may_export() {
            return self.ask_for_export_folder(false, cx);
        }
        self.enqueue(None, true, cx);
    }
    /// The first time it asks for a folder, and is on once there is one
    pub fn toggle_auto_export(&mut self, cx: &mut Context<Self>) {
        let on = !self.exporting.set.auto;
        if on && self.exporting.set.folder.is_none() {
            return self.ask_for_export_folder(true, cx);
        }
        self.set_export(Export { auto: on, ..self.exporting.set.clone() }, cx);
    }
    pub fn toggle_export_format(&mut self, format: Format, cx: &mut Context<Self>) {
        let mut set = self.exporting.set.clone();
        set.toggle(format);
        self.set_export(set, cx);
    }
    /// `auto`: whether it then goes on by itself; otherwise the mix is exported once
    pub fn ask_for_export_folder(&mut self, auto: bool, cx: &mut Context<Self>) {
        self.close_menu(cx);
        self.ask_for_path(true, "Export here", cx, move |me, paths, cx| me.use_export_folder(&paths[0], auto, cx));
    }
    pub fn use_export_folder(&mut self, folder: &Path, auto: bool, cx: &mut Context<Self>) {
        let auto = auto || self.exporting.set.auto;
        self.set_export(Export { auto, folder: Some(folder.to_string_lossy().into()), ..self.exporting.set.clone() }, cx);
        if !auto && !self.mix.clips.is_empty() {
            self.export_now(cx);
        }
    }
    fn set_export(&mut self, set: Export, cx: &mut Context<Self>) {
        if let Err(why) = self.backend.set_export(set.clone()) {
            return self.say(why, cx);
        }
        self.exporting.set = set;
        app_menu::set(self.exporting.set.auto, cx);
        // The files are there at once, not only after the next change
        if self.exports_itself() {
            self.enqueue(None, true, cx);
        } else {
            self.exporting.waiting = None;
        }
        cx.notify();
    }
    /// A mix without a name would be written over by the next one
    fn exports_itself(&self) -> bool {
        let set = &self.exporting.set;
        set.auto && set.folder.is_some() && !set.formats.is_empty() && !self.papers.is_untitled() && !self.mix.clips.is_empty() && self.hole().is_none()
    }
    /// After a change of the mix
    pub(super) fn export_soon(&mut self, cx: &mut Context<Self>) {
        self.exporting.ended = Progress::Idle;
        if !self.exports_itself() {
            self.exporting.waiting = None;
        } else if self.exporting.waiting.is_none() {
            let count = cx.spawn(async move |this, cx| {
                for passed in 1..=EVERY {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let _ = this.update(cx, |me, cx| {
                        if let Some(waiting) = &mut me.exporting.waiting {
                            waiting.0 = passed;
                        }
                        cx.notify();
                    });
                }
                let _ = this.update(cx, |me, cx| {
                    if me.exports_itself() {
                        me.enqueue(None, false, cx);
                    }
                });
            });
            self.exporting.waiting = Some((0, count));
        }
    }
    /// The user goes to another program, maybe to open the playlist there. Sound takes long: that waits for its minute
    pub fn export_before_leaving(&mut self, cx: &mut Context<Self>) {
        if self.exporting.waiting.is_some() && self.exports_itself() && !self.exporting.set.formats.contains(&Format::Mp3) {
            self.enqueue(None, false, cx);
        }
    }
    /// Another mix is about to be opened
    pub(super) fn leave_export(&mut self, cx: &mut Context<Self>) {
        if self.exporting.waiting.is_some() && self.exports_itself() {
            self.enqueue(None, false, cx);
        }
        self.exporting.waiting = None;
        self.exporting.ended = Progress::Idle;
    }
    /// What was changed when the app was quit goes out now. Until its tracks are known a mix cannot be compared
    pub(super) fn resume_export(&mut self, cx: &mut Context<Self>) {
        if !self.is_analysed() {
            return;
        }
        if let Some(id) = self.papers.id.as_ref().filter(|_| self.exports_itself()) {
            if self.backend.is_export_old(id, self.papers.name(), &self.mix) {
                self.export_soon(cx);
            }
        }
    }
}
