// What several effects need. Display values here have no end upwards: light above white stays above 1.
fn open_display(c: vec3f) -> vec3f {
    let up_to_white = select(1.055 * pow(max(c, ZERO), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
    return select(up_to_white, 1.0 + (c - 1.0) / 2.275, c > ONE);
}

fn open_light(d: vec3f) -> vec3f {
    let up_to_white = select(pow(max(d + 0.055, ZERO) / 1.055, vec3f(2.4)), d / 12.92, d <= vec3f(0.04045));
    return select(up_to_white, 1.0 + (d - 1.0) * 2.275, d > ONE);
}

// The colour of a texel as he sees it, black 0 and white 1, without alpha. `lit` goes back.
fn seen(c: vec4f) -> vec3f {
    return open_display(without_alpha(c));
}

fn lit(d: vec3f, alpha: f32) -> vec4f {
    return vec4f(open_light(d) * alpha, alpha);
}

fn is_inside(uv: vec2f, area: vec4f) -> bool {
    return all(uv >= area.xy) && all(uv <= area.zw);
}

// Is this texel on the layer? One that only partly is counts too: the last cut is made when the layer is laid down.
// Only for the uv of the texel itself.
fn fills(uv: vec2f, area: vec4f) -> bool {
    let hair = fwidth(uv) * 0.49;
    return is_inside(uv, area + vec4f(-hair, hair));
}

// There and back again: 0..1 is itself, 1..2 goes back.
fn mirrored(q: vec2f) -> vec2f {
    return 1.0 - abs(1.0 - (q - 2.0 * floor(q / 2.0)));
}

// The picture at `at`, which may lie outside. area: the layer in uv. how: half a texel in uv, then what lies outside:
// 0 the edge drawn out, 1 mirrored, 2 nothing outside the whole picture, 3 nothing outside the layer.
fn read_edge(picture: texture_2d<f32>, at: vec2f, area: vec4f, how: vec4f) -> vec4f {
    let edges = u32(how.z);
    if edges == 2u {
        return select(vec4f(0.0), read(picture, at), is_inside(at, vec4f(0.0, 0.0, 1.0, 1.0)));
    }
    if edges == 3u && !is_inside(at, area) {
        return vec4f(0.0);
    }
    var uv = at;
    let size = area.zw - area.xy;
    if edges == 1u {
        uv = area.xy + mirrored((uv - area.xy) / size) * size;
    }
    return read(picture, clamp(uv, area.xy + how.xy, area.zw - how.xy));
}

// Outside the layer an effect that stays inside it changes nothing.
fn is_past(uv: vec2f, area: vec4f, how: vec4f) -> bool {
    let fills = fills(uv, area);
    return u32(how.z) != 2u && !fills;
}

// Where a made picture is asked: pixels from its centre, turned with it. sizes: what the texture covers, in pixels.
// turn: the centre counted from the middle of the layer, cosine and sine.
fn spot(uv: vec2f, area: vec4f, sizes: vec4f, turn: vec4f) -> vec2f {
    let q = (uv - (area.xy + area.zw) / 2.0) * sizes.xy - turn.xy;
    return vec2f(q.x * turn.z + q.y * turn.w, q.y * turn.z - q.x * turn.w);
}

fn hash_bits(p: vec3f) -> vec3u {
    let many = vec3u(1597334673u, 3812015801u, 2798796415u);
    let q = vec3u(vec3i(p)) * many;
    var r = (q.x ^ q.y ^ q.z) * many;
    r ^= r >> vec3u(15u);
    return r & vec3u(0xffffu);
}

// Three numbers 0..1 that seem random but are always the same for the same whole numbers.
fn random3(p: vec3f) -> vec3f {
    return vec3f(hash_bits(p)) / 65535.0;
}

// What a texel has of the two other colours. balance: 0 the lowest of them, 1 the highest.
fn rest_of(d: vec3f, screen: u32, balance: f32) -> f32 {
    let a = d[(screen + 1u) % 3u];
    let b = d[(screen + 2u) % 3u];
    return mix(min(a, b), max(a, b), balance);
}

// No more of the screen's colour than of the two others.
fn without_spill(d: vec3f, screen: u32, balance: f32, strength: f32) -> vec3f {
    let less = mix(d[screen], min(d[screen], rest_of(d, screen, balance)), strength);
    return select(d, vec3f(less), vec3u(0u, 1u, 2u) == vec3u(screen));
}

// Map Range. range: from lowest, from highest, to lowest, to highest. how: the way between, steps, clamp.
fn ranged(d: vec3f, range: vec4f, how: vec4f) -> vec3f {
    let to = range.zw;
    var wide = range.y - range.x;
    if abs(wide) < 1e-5 {
        wide = 1e-5;
    }
    var f = (d - range.x) / wide;
    switch u32(how.x) {
        case 1u: {
            f = floor(f * (how.y + 1.0)) / max(how.y, 1.0);
        }
        case 2u: {
            f = clamp(f, ZERO, ONE);
            f = f * f * (3.0 - 2.0 * f);
        }
        case 3u: {
            f = clamp(f, ZERO, ONE);
            f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        }
        default: {}
    }
    var out = to.x + f * (to.y - to.x);
    if how.z > 0.5 {
        out = clamp(out, vec3f(min(to.x, to.y)), vec3f(max(to.x, to.y)));
    }
    return out;
}
