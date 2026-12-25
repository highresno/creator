// For nodes. A node that reads numbers has them in row 0; row 1 says which ones come from a picture instead: they are
// side by side in picture_0, and their alphas in picture_1.
fn numbers_at(uv: vec2f) -> vec4f {
    return select(rows[0], read(picture_0, uv), rows[1] > vec4f(0.5));
}

fn alpha_at(uv: vec2f) -> f32 {
    let all = read(picture_1, uv) * rows[1];
    return max(max(all.x, all.y), max(all.z, all.w));
}

// Two numbers that are as good as the same, when a picture held one of them.
fn same(a: f32, b: f32) -> bool {
    return abs(a - b) < 0.002 * max(abs(b), 1.0);
}

// The one number a texel stands for: black 0, white 1.
fn number_of(c: vec4f) -> f32 {
    return light_of(seen(c));
}

// A picture of numbers that lies over a part of this one. Past the part of it that counts it stays as at the edge.
fn number_in_map(map: texture_2d<f32>, uv: vec2f, place: vec4f, inside: vec4f) -> f32 {
    return number_of(read(map, clamp((uv - place.xy) / place.zw, inside.xy, max(inside.xy, inside.zw))));
}

fn to_hsv(c: vec3f) -> vec3f {
    let value = max(c.r, max(c.g, c.b));
    let spread = value - min(c.r, min(c.g, c.b));
    if spread <= 0.0 {
        return vec3f(0.0, 0.0, value);
    }
    var hue = (c.r - c.g) / spread + 4.0;
    if value == c.r {
        hue = (c.g - c.b) / spread + 6.0;
        hue -= 6.0 * floor(hue / 6.0);
    } else if value == c.g {
        hue = (c.b - c.r) / spread + 2.0;
    }
    return vec3f(hue / 6.0, select(0.0, spread / value, value != 0.0), value);
}

fn from_hsv(c: vec3f) -> vec3f {
    let turned = vec3f(5.0, 3.0, 1.0) + c.x * 6.0;
    let k = turned - 6.0 * floor(turned / 6.0);
    return c.z - c.z * c.y * clamp(min(k, 4.0 - k), vec3f(0.0), vec3f(1.0));
}
