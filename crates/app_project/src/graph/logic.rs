//! What the nodes make of plain numbers. The shaders in `app_render` do the same for every pixel; a test there holds the
//! two against each other.

fn whole(on: bool) -> f64 {
    f64::from(u8::from(on))
}

/// The Math node. What has no answer is 0, never a number that is not real.
pub fn math(op: &str, a: f64, b: f64) -> f64 {
    let out = match op {
        "add" => a + b,
        "subtract" => a - b,
        "multiply" => a * b,
        "divide" if b != 0.0 => a / b,
        "power" => a.powf(b),
        "logarithm" if a > 0.0 && b > 0.0 && b != 1.0 => a.ln() / b.ln(),
        "sqrt" => a.max(0.0).sqrt(),
        "absolute" => a.abs(),
        "exponent" => a.exp(),
        "minimum" => a.min(b),
        "maximum" => a.max(b),
        "less_than" => whole(a < b),
        "greater_than" => whole(a > b),
        "sign" => whole(a > 0.0) - whole(a < 0.0),
        "round" => (a + 0.5).floor(),
        "floor" => a.floor(),
        "ceil" => a.ceil(),
        "fraction" => a - a.floor(),
        "modulo" if b != 0.0 => a % b,
        "snap" if b != 0.0 => (a / b).floor() * b,
        "snap" => a,
        "sine" => a.sin(),
        "cosine" => a.cos(),
        "tangent" => a.tan(),
        _ => 0.0,
    };
    if out.is_finite() { out } else { 0.0 }
}

pub fn compare(op: &str, a: f64, b: f64, slack: f64) -> bool {
    match op {
        "less_than" => a < b,
        "less_equal" => a <= b,
        "greater_than" => a > b,
        "greater_equal" => a >= b,
        "equal" => (a - b).abs() <= slack,
        "not_equal" => (a - b).abs() > slack,
        _ => false,
    }
}

/// The answers of a logic operation for (off, off), (off, on), (on, off) and (on, on).
pub fn logic_table(op: &str) -> [bool; 4] {
    match op {
        "and" => [false, false, false, true],
        "or" => [false, true, true, true],
        "not" => [true, true, false, false],
        "xor" => [false, true, true, false],
        "xnor" => [true, false, false, true],
        "nand" => [true, true, true, false],
        "nor" => [true, false, false, false],
        "nimply" => [false, false, true, false],
        "imply" => [true, true, false, true],
        _ => [false; 4],
    }
}

pub fn logic(op: &str, a: bool, b: bool) -> bool {
    let [neither, second, first, both] = logic_table(op);
    match (a, b) {
        (false, false) => neither,
        (false, true) => second,
        (true, false) => first,
        (true, true) => both,
    }
}

/// Hue, saturation and value of a color, all 0..1.
pub fn to_hsv([r, g, b]: [f64; 3]) -> [f64; 3] {
    let value = r.max(g).max(b);
    let spread = value - r.min(g).min(b);
    if spread <= 0.0 {
        return [0.0, 0.0, value];
    }
    let hue = if value == r {
        ((g - b) / spread + 6.0) % 6.0
    } else if value == g {
        (b - r) / spread + 2.0
    } else {
        (r - g) / spread + 4.0
    };
    [hue / 6.0, if value == 0.0 { 0.0 } else { spread / value }, value]
}

pub fn from_hsv([h, s, v]: [f64; 3]) -> [f64; 3] {
    [5.0, 3.0, 1.0].map(|n: f64| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    })
}

/// The Map Range effect on one number.
pub fn map_range(value: f64, from: [f64; 2], to: [f64; 2], how: &str, steps: f64, clamp: bool) -> f64 {
    let width = from[1] - from[0];
    let share = (value - from[0]) / if width.abs() < 1e-5 { 1e-5 } else { width };
    let held = share.clamp(0.0, 1.0);
    let share = match how {
        "stepped" => (share * (steps + 1.0)).floor() / steps.max(1.0),
        "smooth" => held * held * (3.0 - 2.0 * held),
        "smoother" => held * held * held * (held * (held * 6.0 - 15.0) + 10.0),
        _ => share,
    };
    let out = to[0] + share * (to[1] - to[0]);
    if clamp { out.clamp(to[0].min(to[1]), to[0].max(to[1])) } else { out }
}

/// A number from 0 to 1 that is always the same for the same numbers. Counted in whole numbers, so a shader gives the
/// same one.
pub fn chance(from: [f64; 3]) -> f64 {
    let mix = |hash: u32, bits: u32| {
        let mixed = (hash ^ bits).wrapping_mul(1_540_483_477);
        mixed ^ (mixed >> 15)
    };
    // -0 and 0 are the same number.
    let hash = from.iter().fold(2_166_136_261, |hash, n| mix(hash, (*n as f32 + 0.0).to_bits()));
    let hash = hash.wrapping_mul(1_540_483_477);
    let hash = (hash ^ (hash >> 13)).wrapping_mul(3_266_489_917);
    f64::from((hash ^ (hash >> 16)) & 0xff_ffff) / f64::from(0xff_ffff)
}
