//! The mix as files for DJ software: saved once where the user says, or kept up to date in a folder by itself.
use super::Planner;
use crate::app_menu;
use crate::backend::Export;
use crate::export::{self, Format};
use gpui::{AppContext, Context, Task};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Changes go out together, no more often than this
pub const EVERY: u32 = 60;

/// How far the open mix is
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// Nothing was exported yet, or it was changed since
    Idle,
    /// Changed, and so many seconds have passed of those it waits for more
    Waiting(u32),
    Writing,
    Done,
    Failed(String),
}
pub struct Exporting {
    /// The same as in the settings
    pub set: Export,
    pub progress: Progress,
    /// Something changed since the last export
    waiting: Option<Task<()>>,
    /// The number of the last export asked for, and of the last one done
    asked: u64,
    done: Arc<Mutex<u64>>,
}
impl Exporting {
    pub fn new(set: Export) -> Self {
        Self { set, progress: Progress::Idle, waiting: None, asked: 0, done: Arc::default() }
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
        let bytes = format.write(self.papers.name(), &self.mix);
        self.in_background(
            // Straight into the file: the app of the App Store may write that one alone, and nothing beside it
            move |_| std::fs::write(&path, &bytes).map(|()| path).map_err(|e| format!("Cannot export: {e}")),
            cx,
            |me, path, cx| {
                me.say(format!("Exported to {}", path.file_name().unwrap_or_default().to_string_lossy()), cx);
            },
        );
    }

    /* ---------- into the folder ---------- */

    pub fn export_now(&mut self, cx: &mut Context<Self>) {
        if self.mix.clips.is_empty() {
            return self.say("There is nothing in the mix to export", cx);
        }
        if self.exporting.set.formats.is_empty() {
            return self.say("Choose what to export for first", cx);
        }
        if self.exporting.set.folder.is_none() {
            return self.ask_for_export_folder(false, cx);
        }
        self.flush();
        self.export_aside(true, cx);
    }
    /// Writes the files as the mix is now, unless something newer was written already
    fn exported(&mut self) -> Option<impl FnOnce() -> Result<(), String> + Send + 'static> {
        let id = self.papers.id.clone()?;
        let exporting = &mut self.exporting;
        exporting.waiting = None;
        exporting.progress = Progress::Writing;
        exporting.asked += 1;
        let (number, done) = (exporting.asked, exporting.done.clone());
        let (name, mix, backend) = (self.papers.name().to_string(), self.mix.clone(), self.backend.clone());
        Some(move || {
            let mut done = done.lock().unwrap();
            if *done < number {
                backend.export_mix(&id, &name, &mix)?;
                *done = number;
            }
            Ok(())
        })
    }
    /// `tell`: also when it went well
    fn export_aside(&mut self, tell: bool, cx: &mut Context<Self>) {
        let Some(write) = self.exported() else { return };
        cx.notify();
        let number = self.exporting.asked;
        let written = cx.background_spawn(async move { write() });
        cx.spawn(async move |this, cx| {
            let written = written.await;
            let _ = this.update(cx, |me, cx| {
                // Another one may be on its way, or another mix open
                if me.exporting.asked == number && me.exporting.progress == Progress::Writing {
                    me.exporting.progress = written.as_ref().map_or_else(|why| Progress::Failed(why.clone()), |()| Progress::Done);
                }
                match written {
                    Err(why) => me.say(why, cx),
                    Ok(()) if tell => me.say(format!("Exported to {}", me.exporting.folder_name().unwrap_or_default()), cx),
                    Ok(()) => cx.notify(),
                }
            });
        })
        .detach();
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
    pub fn use_export_folder(&mut self, folder: &std::path::Path, auto: bool, cx: &mut Context<Self>) {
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
            self.export_now(cx);
        } else {
            self.exporting.waiting = None;
            self.exporting.progress = Progress::Idle;
        }
        cx.notify();
    }
    /// A mix without a name would be written over by the next one
    fn exports_itself(&self) -> bool {
        let set = &self.exporting.set;
        set.auto && set.folder.is_some() && !set.formats.is_empty() && !self.papers.is_untitled() && !self.mix.clips.is_empty()
    }
    /// After a change of the mix
    pub(super) fn export_soon(&mut self, cx: &mut Context<Self>) {
        if !self.exports_itself() {
            self.exporting.waiting = None;
            self.exporting.progress = Progress::Idle;
        } else if self.exporting.waiting.is_none() {
            self.exporting.progress = Progress::Waiting(0);
            self.exporting.waiting = Some(cx.spawn(async move |this, cx| {
                for passed in 1..=EVERY {
                    cx.background_executor().timer(Duration::from_secs(1)).await;
                    let _ = this.update(cx, |me, cx| {
                        me.exporting.progress = Progress::Waiting(passed);
                        cx.notify();
                    });
                }
                let _ = this.update(cx, |me, cx| {
                    if me.exports_itself() {
                        me.export_aside(false, cx);
                    }
                });
            }));
        }
    }
    /// Without waiting for the minute: the mix is being left, or the user goes to another program
    pub fn finish_export(&mut self) {
        if self.exporting.waiting.take().is_none() || !self.exports_itself() {
            return;
        }
        let Some(write) = self.exported() else { return };
        self.exporting.progress = match write() {
            Ok(()) => Progress::Done,
            Err(why) => {
                self.message.clone_from(&why);
                Progress::Failed(why)
            }
        };
    }
    /// Another mix is about to be opened
    pub(super) fn leave_export(&mut self) {
        self.finish_export();
        self.exporting.progress = Progress::Idle;
    }
}
