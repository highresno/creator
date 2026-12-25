// Perlin noise in three dimensions, in layers. Numbers: scale, detail, roughness, evolution. row 2: seed, the seed comes
// from picture_1, and how large the layer is.
fn way(at: vec3f) -> vec3f {
    let q = vec3u(vec3i(at)) * vec3u(1597334673u, 3812015801u, 2798796415u);
    var r = (q.x ^ q.y ^ q.z) * vec3u(1597334673u, 3812015801u, 2798796415u);
    r ^= r >> vec3u(15u);
    return normalize(vec3f(r & vec3u(0xffffu)) / 32767.5 - 1.0 + 1e-4);
}

fn perlin(p: vec3f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var r: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        let c = vec3f(f32(k & 1u), f32((k >> 1u) & 1u), f32((k >> 2u) & 1u));
        r[k] = dot(way(i + c), f - c);
    }
    let near = mix(mix(r[0], r[1], w.x), mix(r[2], r[3], w.x), w.y);
    let far = mix(mix(r[4], r[5], w.x), mix(r[6], r[7], w.x), w.y);
    return mix(near, far, w.z);
}

// Far from zero there are too few decimals left for a place, so a large seed is mixed to one that is near.
fn near_seed(seed: f32) -> f32 {
    if abs(seed) <= 1000.0 {
        return seed;
    }
    var bits = bitcast<u32>(seed) * 2654435761u;
    bits ^= bits >> 15u;
    bits *= 2246822519u;
    bits ^= bits >> 13u;
    return f32(bits & 0xffffu) / 65.536;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let n = numbers_at(in.uv);
    let detail = clamp(n.y, 0.0, 12.0);
    let roughness = clamp(n.z, 0.0, 1.0);
    let seed = near_seed(select(rows[2].x, read(picture_1, in.uv).r, rows[2].y > 0.5));
    let size = rows[2].zw;
    let away = vec3f(seed * 17.13 + 100.0, seed * 31.7 + 100.0, seed * 7.9);
    let p = vec3f((in.uv - 0.5) * size / min(size.x, size.y) * n.x, n.w) + away;
    var sum = 0.0;
    var strength = 1.0;
    var total = 0.0;
    var finer = 1.0;
    let whole = u32(detail);
    for (var i = 0u; i <= whole; i++) {
        sum += perlin(p * finer) * strength;
        total += strength;
        strength *= roughness;
        finer *= 2.0;
    }
    // A layer that is only partly there, so the detail can be animated.
    let part = fract(detail);
    if part > 0.0 {
        sum += perlin(p * finer) * strength * part;
        total += strength * part;
    }
    return lit(vec3f(clamp(sum / total * 1.1 + 0.5, 0.0, 1.0)), 1.0);
}
