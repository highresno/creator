//! Values taken from a colour in the picture: what should be grey, what colour the haze has, and the colours of the mixer
//! by pulling at one of them.

use super::Tool;
use super::mixer::HUES;
use crate::fields::drag_is_kept;
use crate::grip::{Grip, grip};
use crate::{Desk, cursors, keys, menu};
use app_project::schema::MIXED;
use app_project::{Address, EditError, ItemId, Thing, Value};
use egui::{Id, Pos2, Response, Ui};

/// A small picture of what goes into an effect or comes out of it, multiplied with alpha.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Taken<T> {
    /// Left, top, right, bottom, in pixels of the layer.
    pub edges: [f64; 4],
    pub size: [u32; 2],
    pub rgba: Vec<T>,
}

/// As light.
pub type Before = Taken<f32>;
/// As the screen shows it, 8 bits each.
pub type After = Taken<u8>;

impl<T: Copy> Taken<T> {
    /// Which pixel is there. `None` = it is outside.
    fn pixel_at(&self, [x, y]: [f64; 2]) -> Option<[i64; 2]> {
        let [left, top, right, bottom] = self.edges;
        let [w, h] = self.size.map(f64::from);
        let (u, v) = ((x - left) / (right - left), (y - top) / (bottom - top));
        let is_in = |n: f64| (0.0..1.0).contains(&n);
        (is_in(u) && is_in(v)).then_some([(u * w) as i64, (v * h) as i64])
    }

    fn pixel(&self, [x, y]: [i64; 2]) -> Option<[T; 4]> {
        let [w, h] = self.size.map(i64::from);
        if !(0..w).contains(&x) || !(0..h).contains(&y) {
            return None;
        }
        self.rgba.as_chunks::<4>().0.get((y * w + x) as usize).copied()
    }
}

impl After {
    /// Red, green and blue there, up to 255.
    pub(super) fn color(&self, at: [f64; 2]) -> Option<[f32; 3]> {
        let [r, g, b, a] = self.pixel(self.pixel_at(at)?)?.map(f32::from);
        (a > 0.0).then(|| [r, g, b].map(|n| (n * 255.0 / a).round().min(255.0)))
    }
}

/// So many pixels to each side are taken together, so a grain of noise does not decide.
const AROUND: i64 = 2;
const AROUND_HAZE: i64 = 4;
/// How much a point of pulling changes a colour.
const PULL: f64 = 0.6;
/// As much of each as white balance has (`effects/grade`).
const WARM: f64 = 0.35;
const PINK: f64 = 0.25;
/// Haze is never darker than this.
const LEAST_HAZE: f64 = 0.05;

impl Before {
    /// The light around a place. `None` = there is nothing.
    fn light(&self, at: [f64; 2], around: i64) -> Option<[f64; 3]> {
        let [x, y] = self.pixel_at(at)?;
        let mut sum = [0.0; 4];
        for (dx, dy) in (-around..=around).flat_map(|dx| (-around..=around).map(move |dy| (dx, dy))) {
            for (sum, n) in sum.iter_mut().zip(self.pixel([x + dx, y + dy]).unwrap_or_default()) {
                *sum += f64::from(n);
            }
        }
        let [r, g, b, a] = sum;
        (a > 1e-3).then(|| [r / a, g / a, b / a])
    }
}

/// Temperature and tint that make this light grey, from -100 to 100. `None` = it is black, or a colour has nothing.
fn to_grey([r, g, b]: [f64; 3]) -> Option<[f64; 2]> {
    if r.min(g).min(b) <= 0.0 {
        return None;
    }
    let warm = ((b - r) / (WARM * (r + b))).clamp(-1.0, 1.0);
    let light = r * (1.0 + WARM * warm);
    let pink = ((1.0 - light / g) / PINK).clamp(-1.0, 1.0);
    Some([warm, pink].map(|n| (n * 100.0).round()))
}

/// How much of a hue belongs to each colour of the mixer: a colour between two of them is shared.
fn shares(hue: f64) -> [f64; 8] {
    let turned = |n: f64| n.rem_euclid(360.0);
    let at = |i: usize| HUES.get(i % HUES.len()).copied().unwrap_or_default();
    std::array::from_fn(|i| {
        let off = turned(hue - at(i) + 180.0) - 180.0;
        let wide = if off >= 0.0 { turned(at(i + 1) - at(i)) } else { turned(at(i) - at(i + HUES.len() - 1)) };
        (1.0 - off.abs() / wide).max(0.0)
    })
}

/// The hue of light. `None` = it is grey.
fn hue_of(light: [f64; 3]) -> Option<f64> {
    let [r, g, b] = light.map(|n| app_color::from_linear(n.max(0.0)));
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let wide = most - least;
    if wide < 1e-3 {
        return None;
    }
    let sixth = match most {
        _ if most == r => (g - b) / wide,
        _ if most == g => (b - r) / wide + 2.0,
        _ => (r - g) / wide + 4.0,
    };
    Some((sixth * 60.0).rem_euclid(360.0))
}

/// The colour he pulls at.
#[derive(Clone, Copy)]
struct Pulled {
    shares: [f64; 8],
    last: Pos2,
    by: f64,
}

fn slot() -> Id {
    Id::unique("pulled_color")
}

/// For the viewer, before it uses the pointer itself. `response` = its board, `to_comp` = from the screen to the comp.
/// `true` = a tool has the pointer.
pub fn use_tool(ui: &Ui, desk: &mut Desk, response: &Response, to_comp: impl Fn(Pos2) -> [f64; 2]) -> bool {
    let ctx = ui.ctx();
    let under = ctx.pointer_latest_pos().filter(|_| response.contains_pointer()).map(&to_comp);
    if desk.grading.under != under {
        desk.grading.under = under;
        ctx.request_repaint();
    }
    // The press that took a colour is not a click on the layer too.
    if desk.grading.tool.is_none() && desk.grading.is_spent {
        desk.grading.is_spent = ctx.input(|i| i.pointer.primary_down());
        return true;
    }
    let Some((effect, tool)) = desk.grading.tool else { return false };
    let grip = grip(response);
    let pulled = ctx.data(|d| d.get_temp::<Pulled>(slot()));
    if pulled.is_none() && !menu::any_open(ctx) && !ctx.text_edit_focused() {
        let is_over = response.contains_pointer();
        if grip == Grip::Cancelled || (is_over && keys::cancelled(ctx)) || (!is_over && keys::escaped(ctx)) {
            desk.grading.tool = None;
            return is_over;
        }
    }
    if !response.contains_pointer() && pulled.is_none() {
        return false;
    }
    cursors::tool_box(ctx, tool.icon());
    let done = match grip {
        Grip::Pressed(at) => press(ui, desk, (effect, tool), at, &to_comp),
        Grip::Moved(at) => pulled.map_or(Ok(()), |pulled| pull(ui, desk, effect, pulled, at)),
        Grip::LetGo | Grip::Cancelled if pulled.is_some() => {
            ctx.data_mut(|d| d.remove::<Pulled>(slot()));
            drag_is_kept(desk, grip).map(|_| ())
        }
        _ => Ok(()),
    };
    desk.check(done);
    true
}

fn press(
    ui: &Ui,
    desk: &mut Desk,
    (effect, tool): (ItemId, Tool),
    at: Pos2,
    to_comp: &impl Fn(Pos2) -> [f64; 2],
) -> Result<(), EditError> {
    let around = if tool == Tool::Haze { AROUND_HAZE } else { AROUND };
    let place = desk.app.before_effect(effect, to_comp(at));
    let light = place.zip(desk.grading.before.get(&effect)).and_then(|(at, before)| before.light(at, around));
    let Some(light) = light else { return Ok(()) };
    let value = |key: &str| Address::new(Thing::Item(effect), key);
    match tool {
        Tool::White => {
            let Some([warm, pink]) = to_grey(light) else { return Ok(()) };
            (desk.grading.tool, desk.grading.is_spent) = (None, true);
            desk.app.set_numbers(&[(value("temperature"), warm), (value("tint"), pink)])
        }
        Tool::Haze => {
            let [r, g, b] = light.map(|n| app_color::from_linear(n.max(0.0)).clamp(LEAST_HAZE, 1.0));
            (desk.grading.tool, desk.grading.is_spent) = (None, true);
            desk.app.set_value(&value("haze_color"), |_| Value::Color([r, g, b, 1.0]))
        }
        Tool::Mixer => {
            // It is the colour he sees, not the one the camera saw.
            let share = |key: &str| {
                let now = desk.app.value_now(&value(key)).and_then(|v| v.numbers().first().copied());
                now.unwrap_or(0.0) / 100.0
            };
            let is_off = desk.app.value_now(&value("color_on")) == Some(Value::Bool(false));
            let (warm, pink) = if is_off { (0.0, 0.0) } else { (share("temperature"), share("tint")) };
            let [r, g, b] = light;
            let seen = [r * (1.0 + WARM * warm), g * (1.0 - PINK * pink), b * (1.0 - WARM * warm)];
            if let Some(hue) = hue_of(seen) {
                ui.ctx().data_mut(|d| d.insert_temp(slot(), Pulled { shares: shares(hue), last: at, by: 0.0 }));
            }
            Ok(())
        }
    }
}

fn pull(ui: &Ui, desk: &mut Desk, effect: ItemId, mut pulled: Pulled, at: Pos2) -> Result<(), EditError> {
    let finer = if keys::fine(ui.ctx()) { 0.1 } else { 1.0 };
    pulled.by += f64::from(pulled.last.y - at.y) * PULL * finer;
    pulled.last = at;
    ui.ctx().data_mut(|d| d.insert_temp(slot(), pulled));
    let [pages, colors] = MIXED;
    let Some(page) = pages.get(desk.grading.page) else { return Ok(()) };
    let own = colors.iter().zip(pulled.shares).filter(|(_, share)| *share > 0.0);
    let all = own
        .map(|(color, share)| (Address::new(Thing::Item(effect), &format!("mix_{page}_{color}")), pulled.by * share));
    desk.app.drag_numbers(&all.collect::<Vec<_>>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picked_grey_becomes_grey() {
        for light in [[0.2, 0.18, 0.16], [0.3, 0.33, 0.4], [0.5, 0.5, 0.5]] {
            let [warm, pink] = to_grey(light).unwrap().map(|n| n / 100.0);
            let [r, g, b] = light;
            let [r, g, b] = [r * (1.0 + WARM * warm), g * (1.0 - PINK * pink), b * (1.0 - WARM * warm)];
            assert!((r - g).abs() < 0.01 && (g - b).abs() < 0.01, "{light:?} became {r} {g} {b}");
        }
        assert_eq!(to_grey([0.1, 0.0, 0.1]), None);
    }

    #[test]
    fn a_colour_belongs_to_those_around_it() {
        for hue in 0..360 {
            let all = shares(f64::from(hue));
            assert!((all.iter().sum::<f64>() - 1.0).abs() < 1e-9 && all.iter().filter(|n| **n > 0.0).count() <= 2);
        }
        assert_eq!(shares(45.0)[..3], [0.0, 0.5, 0.5]);
        assert_eq!(hue_of([0.0, 1.0, 0.0]), Some(120.0));
        assert_eq!(hue_of([0.3; 3]), None);
    }

    #[test]
    fn light_is_taken_from_where_he_points_and_without_alpha() {
        let half = [0.1, 0.2, 0.3, 0.5];
        let rgba = [vec![0.0; 8 * 4 * 4], half.repeat(8 * 4)].concat();
        let before = Before { edges: [-10.0, 0.0, 70.0, 80.0], size: [8, 8], rgba };
        let light = before.light([30.0, 70.0], 0).unwrap();
        assert!(light.iter().zip([0.2, 0.4, 0.6]).all(|(a, b)| (a - b).abs() < 1e-6), "{light:?}");
        assert_eq!((before.light([30.0, 5.0], 0), before.light([80.0, 70.0], 2)), (None, None));
    }
}
