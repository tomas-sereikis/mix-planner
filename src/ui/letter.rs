//! A window over the window with something for the maker: the report of a crash, or whatever the user wants to say.
use super::controls::{button, field, tip};
use super::look::{self, faint};
use super::text_input::TextInput;
use crate::report;
use gpui::prelude::*;
use gpui::{deferred, div, px, rgb, Context, Div, Entity, EventEmitter, Focusable, FontWeight, MouseButton, Window};
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Asking,
    Sending,
    Sent,
    Failed,
}
pub struct Letter {
    /// Of a crash: what was written down, and the folder it is in
    crash: Option<(String, PathBuf)>,
    note: Entity<TextInput>,
    email: Entity<TextInput>,
    /// The report itself is shown
    unfolded: bool,
    state: State,
}
pub enum Answer {
    /// The fields to type in are gone
    Sent,
    Closed,
}
impl EventEmitter<Answer> for Letter {}

impl Letter {
    fn new(crash: Option<(String, PathBuf)>, window: &mut Window, cx: &mut gpui::App) -> Entity<Self> {
        let hint = if crash.is_some() { "What were you doing? (optional)" } else { "What is missing, wrong, or good?" };
        let note = cx.new(|cx| TextInput::new(hint, cx).area());
        let email = cx.new(|cx| TextInput::new("Email, if you want an answer (optional)", cx));
        note.update(cx, |n, cx| n.start(window, cx));
        cx.new(|_| Self { crash, note, email, unfolded: false, state: State::Asking })
    }
    /// If the last run ended with one
    pub fn of_crash(data: PathBuf, window: &mut Window, cx: &mut gpui::App) -> Option<Entity<Self>> {
        let report = report::waiting(&data)?;
        Some(Self::new(Some((report, data)), window, cx))
    }
    pub fn feedback(window: &mut Window, cx: &mut gpui::App) -> Entity<Self> {
        Self::new(None, window, cx)
    }

    fn answered(&self) {
        if let Some((_, data)) = &self.crash {
            report::answered(data);
        }
    }
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.answered();
        cx.emit(Answer::Closed);
    }
    /// The keys that do something here; the others are typed
    pub fn key(&mut self, key: &str, command: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let in_note = self.note.focus_handle(cx).is_focused(window);
        match key {
            "escape" => self.close(cx),
            "enter" if in_note && !command && self.state != State::Sent => self.note.update(cx, TextInput::new_line),
            "enter" => self.send(cx),
            "tab" => if in_note { &self.email } else { &self.note }.update(cx, |field, cx| field.start(window, cx)),
            _ => return false,
        }
        true
    }
    fn send(&mut self, cx: &mut Context<Self>) {
        let [note, email] = [&self.note, &self.email].map(|f| f.read(cx).text().trim().to_string());
        match self.state {
            State::Sending => return,
            State::Sent => return self.close(cx),
            // There is nothing in it
            _ if self.crash.is_none() && note.is_empty() => return,
            State::Asking | State::Failed => self.state = State::Sending,
        }
        let about = self.crash.as_ref().map_or_else(report::about, |(text, _)| text.clone());
        let about = if email.is_empty() { about } else { format!("Answer to: {email}\n\n{about}") };
        let sent = cx.background_spawn(async move { report::send(&note, &about) });
        cx.spawn(async move |this, cx| {
            let sent = sent.await.is_ok();
            let _ = this.update(cx, |me, cx| {
                me.state = if sent { State::Sent } else { State::Failed };
                if sent {
                    me.answered();
                    cx.emit(Answer::Sent);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn words(&self) -> (&'static str, &'static str) {
        match (self.state, self.crash.is_some()) {
            (State::Sent, true) => ("Thank you", "The report was sent."),
            (State::Sent, false) => ("Thank you", "Your feedback was sent."),
            (State::Failed, _) => ("It could not be sent", "Is the internet there? You can try again."),
            (_, true) => ("Mix Planner closed unexpectedly", "Your mix is saved. A short report helps to fix it: it has no track names or files in it."),
            (_, false) => ("Feedback", "Goes straight to the person who makes Mix Planner, with the versions of the app and of macOS."),
        }
    }
    fn report(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (text, _) = self.crash.as_ref()?;
        let unfold = div()
            .id("letter show")
            .debug_selector(|| "letter show".into())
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
            .id("letter report")
            .max_h(px(220.0))
            .overflow_y_scroll()
            .p(px(8.0))
            .bg(rgb(look::WELL))
            .font_family(look::DIGITS)
            .text_size(px(11.0))
            .text_color(rgb(look::QUIET))
            .children(text.lines().map(|l| div().child(l.to_string())).collect::<Vec<_>>());
        Some(div().flex().flex_col().gap(px(8.0)).child(div().flex().child(unfold)).when(self.unfolded, |d| d.child(whole)))
    }
}
impl Render for Letter {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, text) = self.words();
        let asking = self.state != State::Sent;
        let give_up = if self.crash.is_some() { "Don't send" } else { "Cancel" };
        let buttons = div()
            .flex()
            .justify_end()
            .gap(px(6.0))
            .when(asking, |d| d.child(button("letter cancel", give_up, false).on_click(cx.listener(|me, _, _, cx| me.close(cx)))))
            .child(match self.state {
                State::Sending => button("letter send", "Sending…", false),
                State::Sent => button("letter close", "Close", true).on_click(cx.listener(|me, _, _, cx| me.close(cx))),
                _ => button("letter send", "Send", true).on_click(cx.listener(|me, _, _, cx| me.send(cx))),
            });
        let height = if self.crash.is_some() { 48.0 } else { 120.0 };
        let fields =
            |d: Div| d.child(field().h(px(height)).py(px(5.0)).child(self.note.clone())).child(field().child(self.email.clone())).children(self.report(cx));
        let panel = div()
            .debug_selector(|| "letter".into())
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
            .when(asking, fields)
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
