//! He is quicker than the picture now and then, above all after a slow one. A press that is let go of within one picture
//! is never seen as held, and all that begins with a press would miss it: the time ruler, a slider, a node. And the first
//! letters after the key for search would run as keys of their own, before the search is there to take them.

use egui::{Context, Event, Plugin, PointerButton, RawInput};

/// One press in each picture, of a button or a key, and it is not let go of in the same one. What comes after waits with
/// it, so the order stays as he did it. What he writes in a field does not wait.
#[derive(Debug, Default)]
pub(crate) struct QuickPress {
    waiting: Vec<Event>,
}

impl Plugin for QuickPress {
    fn debug_name(&self) -> &'static str {
        "quick_press"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut events = std::mem::take(&mut self.waiting);
        events.append(&mut input.events);
        self.waiting = events.split_off(first_of_next(&events, ctx.text_edit_focused()));
        input.events = events;
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }
    }
}

/// Where what belongs to the next picture begins, else the end.
fn first_of_next(events: &[Event], writes: bool) -> usize {
    let mut held: Vec<PointerButton> = Vec::new();
    let mut has_pressed = false;
    for (n, event) in events.iter().enumerate() {
        let waits = match event {
            Event::PointerButton { button, pressed: true, .. } => {
                held.push(*button);
                has_pressed
            }
            Event::PointerButton { button, .. } => {
                if held.contains(button) {
                    return n;
                }
                continue;
            }
            // A key that repeats because it is held must not pile up.
            Event::Key { pressed: true, repeat: false, .. } if !writes => has_pressed,
            _ => continue,
        };
        if waits {
            return n;
        }
        has_pressed = true;
    }
    events.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Modifiers, pos2};

    fn button(pressed: bool) -> Event {
        let (pos, button) = (pos2(1.0, 1.0), PointerButton::Primary);
        Event::PointerButton { pos, button, pressed, modifiers: Modifiers::NONE }
    }

    #[test]
    fn a_double_click_in_one_picture_becomes_three() {
        let ctx = Context::default();
        let mut quick = QuickPress::default();
        let mut input =
            RawInput { events: vec![button(true), button(false), button(true), button(false)], ..Default::default() };
        quick.input_hook(&ctx, &mut input);
        assert_eq!(input.events, [button(true)]);
        let mut seen = Vec::new();
        while !quick.waiting.is_empty() {
            input.events.clear();
            quick.input_hook(&ctx, &mut input);
            seen.push(input.events.clone());
        }
        assert_eq!(seen, [vec![button(false), button(true)], vec![button(false)]]);
    }

    fn key(key: Key, repeat: bool) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE }
    }

    #[test]
    fn keys_wait_for_each_other_but_not_while_he_writes() {
        let keys = [key(Key::G, false), Event::Text("g".into()), key(Key::X, false)];
        assert_eq!(first_of_next(&keys, false), 2);
        assert_eq!(first_of_next(&keys, true), 3);
        assert_eq!(first_of_next(&[key(Key::ArrowRight, false), key(Key::ArrowRight, true)], false), 2);
        assert_eq!(first_of_next(&[key(Key::G, false), button(true)], false), 1);
    }

    #[test]
    fn a_press_that_is_held_passes_at_once() {
        let mut quick = QuickPress::default();
        let mut input = RawInput { events: vec![button(false), button(true)], ..Default::default() };
        quick.input_hook(&Context::default(), &mut input);
        assert_eq!(input.events.len(), 2);
    }
}
