// A decoded picture becomes linear light, premultiplied, as large as it is needed.
// row 0: 0 = YUV, 1 = whole RGBA, 2 = RGBA with a point, 3 = the same in 16 bits; how many halvings the colour planes are, across and down; the top
// value of alpha (0 = has none). row 1: black, from black to white, the whole colour difference, no colour. row 2: how much
// of the brightness is red and blue, the curve, soft highlights. rows 3-5: to the primaries of Rec.709; the top value of a colour, and in row 4 what the numbers are multiplied with. row 6: the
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
    // As the camera wrote it.
    if rows[2].z > 14.5 {
        return c;
    }
    return vec4f(film_light(c.rgb * rows[4].w, rows[2].z, array<vec3f, 3>(rows[3].xyz, rows[4].xyz, rows[5].xyz), rows[2].w > 0.5) * c.a, c.a);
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
