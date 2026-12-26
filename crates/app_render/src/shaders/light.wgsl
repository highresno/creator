// Between light and what the screen shows (the curve of sRGB), and brightness. In front of every shader that needs one of
// them; the same numbers stand in `app_color` for the processor.
fn curved(c: vec3f) -> vec3f {
    return select(1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

fn straight(d: vec3f) -> vec3f {
    return select(pow(max(d + 0.055, vec3f(0.0)) / 1.055, vec3f(2.4)), d / 12.92, d <= vec3f(0.04045));
}

fn to_display(c: vec3f) -> vec3f {
    return curved(clamp(c, vec3f(0.0), vec3f(1.0)));
}

fn to_light(c: vec3f) -> vec3f {
    return straight(max(c, vec3f(0.0)));
}

// Display values that have no end upwards: light above white stays above 1.
fn open_display(c: vec3f) -> vec3f {
    return select(curved(c), 1.0 + (c - 1.0) / 2.275, c > vec3f(1.0));
}

fn open_light(d: vec3f) -> vec3f {
    return select(straight(d), 1.0 + (d - 1.0) * 2.275, d > vec3f(1.0));
}

fn light_of(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Soft highlights: light from 0.7 and up bends and never gets to 1. As a whole, after its brightest part, so it keeps
// its hue.
fn softened(c: vec3f) -> vec3f {
    let most = max(0.7, max(c.r, max(c.g, c.b)));
    let over = (most - 0.7) / 0.3;
    return c * (0.7 + 0.3 * over / (over + 1.0)) / most;
}
