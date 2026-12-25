//! He is quicker than the picture now and then, above all after a slow one. A press that is let go of within one picture
//! is never seen as held, and all that begins with a press would miss it: the time ruler, a slider, a node. And the first
//! letters after the key for search would run as keys of their own, before the search is there to take them.

use crate::keys;
use egui::{Context, Event, Key, Modifiers, Plugin, PointerButton, RawInput};

/// One press in each picture, of a button or a key (the same key again counts as one), and it is not let go of in the same one, nor in one where the
/// pointer moved: what he drops something on must see it over itself first. Letting go of Ctrl, Shift or Alt right after
/// a button waits too. What comes after waits with it, so the order stays as he did it. What he writes in a text does not wait.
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
        self.waiting = events.split_off(first_of_next(&events, keys::is_writing(ctx)));
        input.events = events;
        if !self.waiting.is_empty() {
            ctx.request_repaint();
        }
    }
}

/// Where what belongs to the next picture begins, else the end.
fn first_of_next(events: &[Event], writes: bool) -> usize {
    let mut held: Vec<PointerButton> = Vec::new();
    let (mut last, mut has_moved, mut has_button) = (None, false, false);
    for (n, event) in events.iter().enumerate() {
        has_button |= matches!(event, Event::PointerButton { .. });
        let press = match event {
            // A key knows what was held with it, a button is seen with what is held at the end of the picture.
            Event::ModifiersChanged(_) if has_button => return n,
            Event::PointerButton { button, pressed: true, .. } => {
                held.push(*button);
                Press::Button
            }
            Event::PointerButton { button, .. } if held.contains(button) || has_moved => return n,
            Event::PointerMoved(_) => {
                has_moved = true;
                continue;
            }
            // A key that repeats because it is held must not pile up.
            Event::Key { repeat: true, .. } => continue,
            other => match keys::as_key(other, Modifiers::CTRL).filter(|_| !writes) {
                Some((key, modifiers)) => Press::Key(key, modifiers),
                None => continue,
            },
        };
        // The same key again, such as undo many times, means the same again and need not wait.
        let again = press != Press::Button && last == Some(press);
        if last.is_some() && !again {
            return n;
        }
        last = Some(press);
    }
    events.len()
}

#[derive(Clone, Copy, PartialEq)]
enum Press {
    Button,
    Key(Key, Modifiers),
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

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

    #[test]
    fn what_he_carries_is_seen_where_it_is_before_it_is_let_go() {
        let there = Event::PointerMoved(pos2(9.0, 9.0));
        assert_eq!(first_of_next(&[there.clone(), button(false)], false), 1);
        assert_eq!(first_of_next(&[button(false), there], false), 2);
    }

    #[test]
    fn a_drop_with_ctrl_is_with_ctrl_when_he_lets_go_of_both_at_once() {
        let ctrl_up = Event::ModifiersChanged(Modifiers::NONE);
        assert_eq!(first_of_next(&[button(false), ctrl_up.clone()], false), 1);
        assert_eq!(first_of_next(&[button(true), ctrl_up.clone()], false), 1);
        assert_eq!(first_of_next(&[ctrl_up, button(false)], false), 2);
    }

    fn key(key: Key, repeat: bool) -> Event {
        Event::Key { key, physical_key: None, pressed: true, repeat, modifiers: Modifiers::NONE }
    }

    #[test]
    fn keys_wait_for_each_other_but_not_while_he_writes() {
        assert_eq!(first_of_next(&[Event::Copy, Event::Paste("a".to_owned())], false), 1);
        let keys = [key(Key::G, false), Event::Text("g".into()), key(Key::X, false)];
        assert_eq!(first_of_next(&keys, false), 2);
        assert_eq!(first_of_next(&keys, true), 3);
        assert_eq!(first_of_next(&[key(Key::ArrowRight, false), key(Key::ArrowRight, true)], false), 2);
        assert_eq!(first_of_next(&[key(Key::G, false), button(true)], false), 1);
        assert_eq!(first_of_next(&[key(Key::Z, false), key(Key::Z, false)], false), 2, "undo twice");
    }

    #[test]
    fn a_press_that_is_held_passes_at_once() {
        let mut quick = QuickPress::default();
        let mut input = RawInput { events: vec![button(false), button(true)], ..Default::default() };
        quick.input_hook(&Context::default(), &mut input);
        assert_eq!(input.events.len(), 2);
    }
}
