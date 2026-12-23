const ZERO = vec3f(0.0);
const HALF = vec3f(0.5);
const ONE = vec3f(1.0);

fn light_of(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

fn saturation_of(c: vec3f) -> f32 {
    return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
}

fn burn(a: vec3f, b: vec3f) -> vec3f {
    return select(ONE - min(ONE, (ONE - a) / max(b, vec3f(1e-5))), ONE, a >= ONE);
}

fn dodge(a: vec3f, b: vec3f) -> vec3f {
    return select(min(ONE, a / max(ONE - b, vec3f(1e-5))), ZERO, a <= ZERO);
}

fn hard(a: vec3f, b: vec3f) -> vec3f {
    return select(ONE - 2.0 * (ONE - a) * (ONE - b), 2.0 * a * b, b < HALF);
}

fn with_light(color: vec3f, light: f32) -> vec3f {
    var c = color + light - light_of(color);
    let low = min(c.r, min(c.g, c.b));
    let high = max(c.r, max(c.g, c.b));
    if low < 0.0 {
        c = light + (c - light) * light / max(light - low, 1e-5);
    }
    if high > 1.0 {
        c = light + (c - light) * (1.0 - light) / max(high - light, 1e-5);
    }
    return c;
}

fn with_saturation(c: vec3f, saturation: f32) -> vec3f {
    let low = min(c.r, min(c.g, c.b));
    let now = saturation_of(c);
    return select(ZERO, (c - low) * saturation / max(now, 1e-5), now > 1e-5);
}
