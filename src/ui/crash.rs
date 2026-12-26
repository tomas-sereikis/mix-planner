//! After a crash: asks whether the report may be sent.
use super::controls::{button, field, tip};
use super::look::{self, faint};
use super::text_input::TextInput;
use crate::report;
use gpui::prelude::*;
use gpui::{deferred, div, px, rgb, Context, Entity, EventEmitter, FontWeight, MouseButton, Window};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Asking,
    Sending,
    Sent,
    Failed,
}
pub struct Crash {
    data: PathBuf,
    report: String,
    note: Entity<TextInput>,
    /// The report itself is shown
    unfolded: bool,
    state: State,
}
pub enum Answer {
    /// The field to type in is gone
    Sent,
    Closed,
}
impl EventEmitter<Answer> for Crash {}

impl Crash {
    /// If the last run ended with one
    pub fn ask(data: PathBuf, window: &mut Window, cx: &mut gpui::App) -> Option<Entity<Self>> {
        let report = report::waiting(&data)?;
        let note = cx.new(|cx| TextInput::new("What were you doing? (optional)", cx));
        note.update(cx, |n, cx| n.start(window, cx));
        Some(cx.new(|_| Self { data, report, note, unfolded: false, state: State::Asking }))
    }
    pub fn close(&mut self, cx: &mut Context<Self>) {
        report::answered(&self.data);
        cx.emit(Answer::Closed);
    }
    pub fn send(&mut self, cx: &mut Context<Self>) {
        match self.state {
            State::Sending => return,
            State::Sent => return self.close(cx),
            State::Asking | State::Failed => self.state = State::Sending,
        }
        let (note, text) = (self.note.read(cx).text().to_string(), self.report.clone());
        let sent = cx.background_spawn(async move { report::send(&note, &text) });
        cx.spawn(async move |this, cx| {
            let sent = sent.await.is_ok();
            let _ = this.update(cx, |me, cx| {
                me.state = if sent { State::Sent } else { State::Failed };
                if sent {
                    report::answered(&me.data);
                    cx.emit(Answer::Sent);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
impl Render for Crash {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, text) = match self.state {
            State::Sent => ("Thank you", "The report was sent."),
            State::Failed => ("The report could not be sent", "Is the internet there? You can try again."),
            _ => ("Mix Planner closed unexpectedly", "Your mix is saved. A short report helps to fix it: it has no track names or files in it."),
        };
        let asking = self.state != State::Sent;
        let buttons = div()
            .flex()
            .justify_end()
            .gap(px(6.0))
            .when(asking, |d| d.child(button("crash later", "Don't send", false).on_click(cx.listener(|me, _, _, cx| me.close(cx)))))
            .child(match self.state {
                State::Sending => button("crash send", "Sending…", false),
                State::Sent => button("crash close", "Close", true).on_click(cx.listener(|me, _, _, cx| me.close(cx))),
                _ => button("crash send", "Send", true).on_click(cx.listener(|me, _, _, cx| me.send(cx))),
            });
        let unfold = div()
            .id("crash show")
            .debug_selector(|| "crash show".into())
            .text_size(px(12.0))
            .text_color(rgb(look::LIT))
            .cursor_pointer()
            .tooltip(tip("Nothing else is sent"))
            .child(if self.unfolded { "Hide the report" } else { "Show what is sent" })
            .on_click(cx.listener(|me, _, _, cx| {
                me.unfolded = !me.unfolded;
                cx.notify();
            }));
        let whole = div()
            .id("crash report")
            .max_h(px(220.0))
            .overflow_y_scroll()
            .p(px(8.0))
            .bg(rgb(look::WELL))
            .font_family(look::DIGITS)
            .text_size(px(11.0))
            .text_color(rgb(look::QUIET))
            .children(self.report.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>());
        let panel = div()
            .debug_selector(|| "crash".into())
            .w(px(460.0))
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(18.0))
            // It is drawn last, away from what the window hands down
            .font_family(look::FONT)
            .text_size(px(13.0))
            .text_color(rgb(look::TEXT))
            .bg(rgb(look::PANEL))
            .border_1()
            .border_color(rgb(0x444444))
            .rounded(px(2.0))
            .shadow_lg()
            .child(div().text_size(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(0xffffff)).child(title))
            .child(div().text_color(rgb(look::QUIET)).child(text))
            .when(asking, |d| d.child(field().child(self.note.clone())).child(div().flex().child(unfold)))
            .when(asking && self.unfolded, |d| d.child(whole))
            .child(buttons);
        let ground = div()
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(faint(0x000000, 0.6))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        deferred(ground.child(panel)).with_priority(3)
    }
}
