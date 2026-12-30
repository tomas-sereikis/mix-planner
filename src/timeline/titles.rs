//! What the button under the pointer does, in words beside it.
use super::hit::{buttons, Button, Hit, BUTTON};
use super::loops::LoopPart;
use super::paint::Picture;
use super::places::HEADER;
use crate::ui::look::{self, letters};
use crate::ui::pen::Pen;
use gpui::rgb;

const HEIGHT: f64 = 20.0;

pub fn title(hit: Hit) -> Option<&'static str> {
    Some(match hit {
        Hit::Button(_, button) => match button {
            Button::Loop => "Loop: then drag over the bars to repeat (L)",
            Button::GridBack => "Move the 32 grid a bar back, with Shift a beat",
            Button::GridForward => "Move the 32 grid a bar forward, with Shift a beat",
            Button::Earlier => "Move the track one place earlier in the mix",
            Button::Later => "Move the track one place later in the mix",
            Button::Show => "Show the track in the list below",
            Button::Alike => "Find tracks that sound alike",
            Button::Remove => "Remove the track from the mix",
            Button::Key => "Show tracks in this key",
        },
        Hit::Loop(_, _, part) => match part {
            LoopPart::Fewer => "Play it fewer times",
            LoopPart::More => "Play it more times",
            LoopPart::Shorter => "Half as long",
            LoopPart::Longer => "Twice as long",
            LoopPart::Remove => "Remove the loop",
            LoopPart::Strip | LoopPart::Beats | LoopPart::Times => return None,
        },
        _ => return None,
    })
}

impl Picture {
    /// Over everything else, under the button or above those of a loop
    pub(super) fn title(&self, pen: &mut Pen) {
        let (Some(text), None) = (title(self.hover), self.held) else { return };
        let (middle, y) = match self.hover {
            Hit::Button(j, button) => {
                let place = buttons(&self.mix, &self.view, j).1.into_iter().find(|(b, _)| *b == button).map(|(_, x)| x + BUTTON / 2.0);
                (place.or(self.pointer), self.lanes.top(j) + HEADER + 3.0)
            }
            Hit::Loop(j, i, part) => {
                let Some((x, top)) = self.loop_button_place((j, i), part) else { return };
                (Some(x), top - HEIGHT - 4.0)
            }
            _ => return,
        };
        let Some(middle) = middle else { return };
        let look = letters(12.0, look::TEXT);
        let wide = pen.width(text, look) + 10.0;
        let x = (middle - wide / 2.0).min(self.view.width - wide - 4.0).max(4.0);
        pen.rounded([x - 1.0, y - 1.0, wide + 2.0, HEIGHT + 2.0], 2.0, rgb(0x555555));
        pen.tag(text, [x, y, HEIGHT], look, rgb(look::PANEL));
    }
}
