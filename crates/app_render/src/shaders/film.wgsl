// A decoded picture becomes linear light, premultiplied, as large as it is needed.
// row 0: 0 = YUV, 1 = whole RGBA, 2 = RGBA with a point, 3 = the same in 16 bits; how many halvings the colour planes are, across and down; the top
// value of alpha (0 = has none). row 1: black, from black to white, the whole colour difference, no colour. row 2: how much
// of the brightness is red and blue, the curve, soft highlights. rows 3-5: to the primaries of Rec.709; the top value of a colour. row 6: the
// picture's size, and how many of its pixels go into one texel, across and down.
@group(0) @binding(0) var<uniform> rows: array<vec4f, 7>;
@group(0) @binding(1) var plane_0: texture_2d<u32>;
@group(0) @binding(2) var plane_1: texture_2d<u32>;
@group(0) @binding(3) var plane_2: texture_2d<u32>;
@group(0) @binding(4) var plane_3: texture_2d<u32>;

@vertex
fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(corner * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

fn power10(x: f32) -> f32 {
    return exp2(x * 3.321928094887362);
}

// The same as `app_color::to_linear`; the numbers there are the makers' own.
fn curve(x: f32) -> f32 {
    switch u32(rows[2].z) {
        case 0u: { return straight(vec3f(x)).x; }
        case 2u: {
            let n = x * 1023.0;
            return select((n - 95.0) * 0.01125 / 76.2102946929, power10((n - 420.0) / 261.5) * 0.19 - 0.01, n >= 171.2102946929);
        }
        case 3u: {
            return select((x - 0.092809) / 5.367655, (power10((x - 0.385537) / 0.24719) - 0.052272) / 5.555556, x > 0.149658);
        }
        case 4u: {
            let a = 2231.8263090677;
            let b = 0.9071358749;
            let c = 0.0928641251;
            if x < 0.0 {
                let s = 7.0 * 0.6931471806 * exp2(7.0 - 14.0 * c / b) / (a * b);
                return x * s + (exp2(6.0 - 14.0 * c / b) - 64.0) / a;
            }
            return (exp2(14.0 * (x - c) / b + 6.0) - 64.0) / a;
        }
        case 5u: { return select((power10(x / 0.224282) - 1.0) / 155.975327 - 0.01, x / 15.1927 - 0.01, x < 0.0); }
        case 6u: {
            return select(exp((x - 0.5300133392) / 0.0869287607) - 0.0054940724, (x - 0.0924657534) / 8.2836059324, x < 0.1338837831);
        }
        case 7u: {
            if x < 0.097465473 {
                return -0.9 * (power10((0.12783901 - x) / 0.36726845) - 1.0) / 14.98325;
            }
            return 0.9 * select((power10((x - 0.12240537) / 0.36726845) - 1.0) / 14.98325, (x - 0.12512219) / 1.9754798, x <= 0.15277891);
        }
        case 8u: { return select(power10((x - 0.598206) / 0.241514) - 0.00873, (x - 0.125) / 5.6, x < 0.181); }
        case 9u: { return select((power10(3.89616 * x - 2.27752) - 0.0108) / 0.9892, (x - 0.0929) / 6.025, x <= 0.14); }
        case 10u: {
            let v = pow(max(x, 0.0), 32.0 / 2523.0);
            return pow(max(v - 0.8359375, 0.0) / (18.8515625 - 18.6875 * v), 16384.0 / 2610.0) * 49.2610837438;
        }
        case 11u: {
            return select((exp((x - 0.55991073) / 0.17883277) + 0.28466892) / 12.0, x * x / 3.0, x <= 0.5) / 0.26496256;
        }
        case 12u: { return pow(max(x, 0.0), 2.19921875); }
        case 13u: { return pow(max(x, 0.0), 1.8); }
        // A distance in metres: 0.3 is black and 300 is white, and each time it doubles is the same step on the screen. Always
        // the same, so nothing flickers when something comes nearer.
        case 14u: { return straight(vec3f(clamp(log(max(x, 0.3) / 0.3) / log(1000.0), 0.0, 1.0))).x; }
        default: { return x; }
    }
}

fn soften(x: f32) -> f32 {
    let over = (x - 0.7) / 0.3;
    return select(x, 0.7 + 0.3 * over / (over + 1.0), x > 0.7);
}

fn inside(at: vec2i, plane: texture_2d<u32>) -> vec2i {
    return clamp(at, vec2i(0), vec2i(textureDimensions(plane)) - 1);
}

// Colour samples stand on every second pixel sideways and, where they are halved downwards too, between two rows.
fn colour(at: vec2i) -> vec2f {
    let halved = vec2i(rows[0].yz);
    let near = at >> vec2u(halved);
    var next = near;
    if halved.x == 1 {
        next.x += at.x & 1;
    }
    var far = 0;
    if halved.y == 1 {
        far = select(-1, 1, (at.y & 1) == 1);
    }
    var sum = vec2f(0.0);
    for (var i = 0; i < 2; i++) {
        let y = near.y + select(0, far, i == 1);
        let weight = select(0.75, 0.25, i == 1) * 0.5;
        for (var j = 0; j < 2; j++) {
            let place = inside(vec2i(select(near.x, next.x, j == 1), y), plane_1);
            sum += vec2f(f32(textureLoad(plane_1, place, 0).x), f32(textureLoad(plane_2, place, 0).x)) * weight;
        }
    }
    return sum;
}

fn stored(at: vec2i) -> vec4f {
    let first = textureLoad(plane_0, at, 0);
    let top = rows[0].w;
    switch u32(rows[0].x) {
        case 0u: {
            let y = (f32(first.x) - rows[1].x) / rows[1].y;
            let uv = (colour(at) - rows[1].w) / rows[1].z * 2.0;
            let weights = rows[2].xy;
            let r = y + uv.y * (1.0 - weights.x);
            let b = y + uv.x * (1.0 - weights.y);
            let g = (y - weights.x * r - weights.y * b) / (1.0 - weights.x - weights.y);
            var a = 1.0;
            if top > 0.0 {
                a = f32(textureLoad(plane_3, at, 0).x) / top;
            }
            // Cameras write brighter than white, as far as the numbers go.
            return clamp(vec4f(r, g, b, a), vec4f(0.0), vec4f(vec3f(rows[3].w), 1.0));
        }
        case 1u: { return vec4f(first) / top; }
        case 3u: {
            return vec4f(unpack2x16float(first.x | (first.y << 16u)), unpack2x16float(first.z | (first.w << 16u)));
        }
        default: { return bitcast<vec4f>(first); }
    }
}

fn light(at: vec2i) -> vec4f {
    let c = stored(inside(at, plane_0));
    let bent = vec3f(curve(c.r), curve(c.g), curve(c.b));
    var out = vec3f(dot(rows[3].xyz, bent), dot(rows[4].xyz, bent), dot(rows[5].xyz, bent));
    if rows[2].w > 0.5 {
        // As a whole, after its brightest part, so it keeps its hue.
        let most = max(0.7, max(out.r, max(out.g, out.b)));
        out *= soften(most) / most;
    }
    return vec4f(out * c.a, c.a);
}

// Between four pixels, or right on one.
fn between(at: vec2f) -> vec4f {
    let low = floor(at - 0.5 + 1e-3);
    let part = at - 0.5 - low;
    let corner = vec2i(low);
    if all(abs(part) < vec2f(2e-3)) {
        return light(corner);
    }
    let above = mix(light(corner), light(corner + vec2i(1, 0)), part.x);
    let below = mix(light(corner + vec2i(0, 1)), light(corner + vec2i(1, 1)), part.x);
    return mix(above, below, part.y);
}

@fragment
fn main(@builtin(position) texel: vec4f) -> @location(0) vec4f {
    let step = rows[6].zw;
    // All pixels that go into this texel count the same, in light.
    let count = vec2i(max(ceil(step - 1e-3), vec2f(1.0)));
    let corner = floor(texel.xy) * step;
    var sum = vec4f(0.0);
    for (var y = 0; y < count.y; y++) {
        for (var x = 0; x < count.x; x++) {
            sum += between(corner + (vec2f(f32(x), f32(y)) + 0.5) / vec2f(count) * step);
        }
    }
    return sum / f32(count.x * count.y);
}
