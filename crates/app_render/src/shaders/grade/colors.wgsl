// All that a texel does by itself, in display values. picture_1: the line of the guided filter for clarity. picture_2: the
// softened brightness for texture. picture_3: 1024 heights for the curves (red, green, blue, all), then 1024 for whites and
// blacks.
// row 0: clarity, texture, contrast, vibrance. 1: saturation, whites, blacks, 1 = there are curves. 2: 1 = there is a mixer,
// 1 = there are wheels, how wide the parts of the wheels are, how far they are moved. 3: vignette: how much, where it begins,
// how round, how soft. 4: the layer in uv. 5: its size. 6-13: the mixer: hue, saturation, luminance. 14-17: the wheels: what
// is added to each colour, and light.
const STEPS = 1023.0;
const TURN = 6.283185307;
const HUES = array<f32, 8>(0.0, 30.0, 60.0, 120.0, 180.0, 240.0, 270.0, 300.0);

fn heights(first: f32, x: f32) -> vec4f {
    let at = clamp(x, 0.0, 1.0) * STEPS;
    let low = min(floor(at), STEPS - 1.0);
    let i = i32(first + low);
    return mix(textureLoad(picture_3, vec2i(i, 0), 0), textureLoad(picture_3, vec2i(i + 1, 0), 0), at - low);
}

// What lies outside 0..1 stays outside by as much.
fn outside(x: f32) -> f32 {
    return max(x - 1.0, 0.0) + min(x, 0.0);
}

// Whites, then blacks.
fn ends(x: f32) -> f32 {
    return heights(STEPS + 1.0, heights(STEPS + 1.0, x).r).g + outside(x);
}

fn curves(c: vec3f) -> vec3f {
    let all = vec3f(heights(0.0, c.r).a, heights(0.0, c.g).a, heights(0.0, c.b).a);
    let own = vec3f(heights(0.0, all.r).r, heights(0.0, all.g).g, heights(0.0, all.b).b);
    return own + vec3f(outside(c.r), outside(c.g), outside(c.b));
}

fn turned(degrees: f32) -> f32 {
    return degrees - 360.0 * floor(degrees / 360.0);
}

// Each colour shares what lies between it and its neighbours with them.
fn mixer(c: vec3f) -> vec3f {
    let p = max(c, ZERO);
    let h = to_hsv(p);
    let hue = h.x * 360.0;
    if h.y <= 1e-4 {
        return c;
    }
    var hues = HUES;
    var by = ZERO;
    for (var i = 0; i < 8; i++) {
        let off = turned(hue - hues[i] + 180.0) - 180.0;
        let wide = select(turned(hues[i] - hues[(i + 7) % 8]), turned(hues[(i + 1) % 8] - hues[i]), off >= 0.0);
        by += rows[6 + i].rgb * max(0.0, 1.0 - abs(off) / wide);
    }
    var out = from_hsv(vec3f(h.x + by.x / 12.0, clamp(h.y * (1.0 + by.y), 0.0, 1.0), h.z));
    let light = light_of(out);
    if light > 1e-6 {
        out *= light_of(p) / light;
    }
    return out * exp2(by.z * h.y);
}

fn wheels(c: vec3f) -> vec3f {
    let bright = clamp(light_of(c), 0.0, 1.0);
    let middle = 0.5 + rows[2].w;
    let dark = 1.0 - smoothstep(0.0, middle + rows[2].z, bright);
    let light = smoothstep(middle - rows[2].z, 1.0, bright);
    let shares = vec4f(dark, max(1.0 - dark - light, 0.0), light, 1.0);
    // Black and white stay as they are.
    let keep = smoothstep(0.0, 0.1, bright) * (1.0 - smoothstep(0.93, 1.0, bright));
    var out = c;
    for (var i = 0; i < 4; i++) {
        out = (out + shares[i] * keep * rows[14 + i].rgb) * exp2(shares[i] * rows[14 + i].a * 0.6);
    }
    return out;
}

fn vignette(uv: vec2f) -> f32 {
    let area = rows[4];
    let half = rows[5].xy / 2.0;
    let at = abs((uv - area.xy) / (area.zw - area.xy) * rows[5].xy - half);
    let begins = rows[3].y;
    let round = rows[3].z;
    let soft = rows[3].w * 0.5;
    let axes = mix(half, vec2f(length(half)), max(round, 0.0));
    let power = 2.0 + max(-round, 0.0) * 6.0;
    let d = at / axes;
    let far = pow(pow(d.x, power) + pow(d.y, power), 1.0 / power);
    let inner = 1.4 - begins * 1.2;
    return exp2(rows[3].x * 2.0 * smoothstep(inner - soft * inner, inner + soft * (1.4 - inner) + 0.02, far));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let whole = read(picture_0, in.uv);
    var c = open_display(max(without_alpha(whole), ZERO));
    let first = light_of(c);
    let held = min(first, 1.0);
    var bright = held;
    if rows[0].x != 0.0 {
        let line = read(picture_1, in.uv);
        let base = (line.r * held + line.g) / max(line.a, 1e-5);
        bright += rows[0].x * 0.8 * (held - base) * (1.0 - pow(2.0 * held - 1.0, 2.0));
    }
    if rows[0].y != 0.0 {
        let soft = read(picture_2, in.uv);
        bright += rows[0].y * 0.9 * clamp(held - soft.r / max(soft.a, 1e-5), -0.1, 0.1);
    }
    if rows[0].z != 0.0 {
        bright -= rows[0].z * 0.6 * sin(TURN * clamp(bright, 0.0, 1.0)) / TURN;
    }
    if first > 1e-5 {
        c *= (max(bright, 0.0) + first - held) / first;
    }
    let whites = rows[1].y;
    let blacks = rows[1].z;
    if whites > 0.0 || blacks < 0.0 {
        c = vec3f(ends(c.r), ends(c.g), ends(c.b));
    } else if whites != 0.0 || blacks != 0.0 {
        // This way round the colours keep their strength.
        let light = open_light(c);
        let y = light_of(light);
        if y > 1e-7 {
            let to = open_light(vec3f(ends(open_display(vec3f(y)).r))).r;
            c = open_display(light * to / y);
        }
    }
    if rows[0].w != 0.0 || rows[1].x != 0.0 {
        let h = to_hsv(max(c, ZERO));
        let skin = clamp(1.0 - abs(h.x * 360.0 - 25.0) / 25.0, 0.0, 1.0) * 0.5;
        let y = light_of(c);
        c = y + (c - y) * max(1.0 + rows[1].x + rows[0].w * (1.0 - h.y) * (1.0 - skin), 0.0);
    }
    if rows[1].w > 0.5 {
        c = curves(c);
    }
    if rows[2].x > 0.5 {
        c = mixer(c);
    }
    if rows[2].y > 0.5 {
        c = wheels(c);
    }
    if rows[3].x != 0.0 {
        c *= vignette(in.uv);
    }
    c = open_light(c);
    // A colour that is stronger than there is loses strength, not light.
    let y = light_of(c);
    let least = min(c.r, min(c.g, c.b));
    if least < 0.0 && y > 0.0 {
        c = y + (c - y) * y / (y - least);
    }
    return vec4f(max(c, ZERO) * whole.a, whole.a);
}
