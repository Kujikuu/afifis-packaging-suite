//! Fast typing. Tab moves to the next box only after the frame is done, so letters that arrive in
//! the same frame would still go to the old box. They wait here until the next box is ready.

use eframe::egui::{self, Context, Event, Key, RawInput};

/// Frames that the next box needs to take the cursor and mark its old value.
const PAUSE: u8 = 2;

#[derive(Default)]
pub struct InTurn {
    waiting: Vec<Event>,
    pause: u8,
}

impl egui::Plugin for InTurn {
    fn debug_name(&self) -> &'static str {
        "typing in turn"
    }
    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        if self.pause > 0 {
            self.pause -= 1;
            self.waiting.append(&mut input.events);
            ctx.request_repaint();
            return;
        }
        if !self.waiting.is_empty() {
            let late = std::mem::replace(&mut input.events, std::mem::take(&mut self.waiting));
            input.events.extend(late);
        }
        let tab = |e: &Event| matches!(e, Event::Key { key: Key::Tab, pressed: true, .. });
        let typed = |e: &Event| matches!(e, Event::Text(_) | Event::Key { pressed: true, .. });
        if let Some(i) = input.events.iter().position(tab) {
            if input.events[i + 1..].iter().any(typed) {
                self.waiting = input.events.split_off(i + 1);
                self.pause = PAUSE - 1;
                ctx.request_repaint();
            }
        }
    }
}
