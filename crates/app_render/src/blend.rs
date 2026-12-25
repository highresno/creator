//! The blend modes: one formula each, for layers, effects and the Blend node.
//!
//! `a` is what lies below, `b` what is laid over, both without alpha. Light is mixed in linear light. The modes that
//! are made around middle grey work on display values (black 0, white 1), as in After Effects.

use app_project::schema::BLEND_MODES;

enum On {
    Light,
    /// Worked out up to white. Light above it in what lies below goes through as white does.
    Display,
    /// The same, but the light is that of what is laid over.
    DisplayOver,
    /// Nothing is left above white: it only gives black and white.
    DisplayWhole,
}

/// In the order of `BLEND_MODES`.
#[rustfmt::skip]
const FORMULAS: &[(&str, On, &str)] = &[
    ("normal", On::Light, "b"),
    ("darken", On::Light, "min(a, b)"),
    ("multiply", On::Light, "a * b"),
    ("color_burn", On::Display, "burn(a, b)"),
    ("linear_burn", On::Display, "max(a + b - ONE, ZERO)"),
    ("darker_color", On::Light, "select(b, a, light_of(a) <= light_of(b))"),
    ("add", On::Light, "a + b"),
    ("lighten", On::Light, "max(a, b)"),
    ("screen", On::Light, "a + min(b, ONE) - a * min(b, ONE)"),
    ("color_dodge", On::Display, "dodge(a, b)"),
    ("lighter_color", On::Light, "select(b, a, light_of(a) >= light_of(b))"),
    ("overlay", On::Display, "hard(b, a)"),
    ("soft_light", On::Display, "select(sqrt(a) * (2.0 * b - ONE) + 2.0 * a * (ONE - b), 2.0 * a * b + a * a * (ONE - 2.0 * b), b < HALF)"),
    ("hard_light", On::Display, "hard(a, b)"),
    ("linear_light", On::Display, "clamp(a + 2.0 * b - ONE, ZERO, ONE)"),
    ("vivid_light", On::Display, "select(dodge(a, 2.0 * b - ONE), burn(a, 2.0 * b), b < HALF)"),
    ("pin_light", On::Display, "select(max(a, 2.0 * b - ONE), min(a, 2.0 * b), b < HALF)"),
    // As near white as the pictures between can say it.
    ("hard_mix", On::DisplayWhole, "step(vec3f(0.998), a + b)"),
    ("difference", On::Light, "abs(a - b)"),
    ("exclusion", On::Light, "max(a + min(b, ONE) - 2.0 * a * min(b, ONE), ZERO)"),
    ("subtract", On::Light, "max(a - b, ZERO)"),
    ("divide", On::Light, "a / max(b, vec3f(1e-4))"),
    ("hue", On::Display, "with_light(with_saturation(b, saturation_of(a)), light_of(a))"),
    ("saturation", On::Display, "with_light(with_saturation(a, saturation_of(b)), light_of(a))"),
    ("color", On::Display, "with_light(b, light_of(a))"),
    ("luminosity", On::DisplayOver, "with_light(a, light_of(b))"),
];

pub(crate) const NORMAL: usize = 0;

/// The number the shaders know a mode by. Never saved: the project holds the name.
pub(crate) fn number(mode: &str) -> usize {
    BLEND_MODES.iter().position(|m| *m == mode).unwrap_or(NORMAL)
}

/// `blend_over(mode, below, above)` in the language of the card.
pub(crate) fn shader() -> String {
    let cases = FORMULAS.iter().enumerate().map(|(i, (_, on, formula))| {
        let shown = format!("on_display({i}u, to_display(a0), to_display(b0))");
        let answer = match on {
            On::Light => (*formula).to_owned(),
            On::Display => format!("{shown} + past_white(a0) * on_display({i}u, ONE, to_display(b0))"),
            On::DisplayOver => format!("{shown} + past_white(b0)"),
            On::DisplayWhole => shown,
        };
        format!("case {i}u: {{ return {answer}; }}\n")
    });
    let display = FORMULAS.iter().enumerate().filter(|(_, (_, on, _))| !matches!(on, On::Light));
    let display = display.map(|(i, (_, _, formula))| format!("case {i}u: {{ return to_light({formula}); }}\n"));
    format!(
        "{}\nfn on_display(mode: u32, a: vec3f, b: vec3f) -> vec3f {{ switch mode {{\n{}default: {{ return b; }} }} }}\n\
         fn blend_colors(mode: u32, a0: vec3f, b0: vec3f) -> vec3f {{ let a = a0; let b = b0; switch mode {{\n{}\
         default: {{ return b; }} }} }}\n{}",
        include_str!("shaders/blend_parts.wgsl"),
        display.collect::<String>(),
        cases.collect::<String>(),
        include_str!("shaders/blend_over.wgsl"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_its_formula() {
        let names: Vec<_> = FORMULAS.iter().map(|(name, ..)| *name).collect();
        assert_eq!(names, BLEND_MODES);
    }
}
