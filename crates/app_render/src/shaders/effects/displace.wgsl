// row 0: strength in uv, how large the noise is in pixels, evolution. 1, 2: as in read_edge. 3: what the texture covers
// in pixels, use picture_1. 4: the middle of the layer in uv. In that one red moves sideways and green up and down; 0.5 does not move.
fn slope(p: vec3f) -> vec3f {
    return normalize(vec3f(hash_bits(p)) / 32767.5 - 1.0 + 1e-4);
}

fn perlin(p: vec3f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let w = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    var r: array<f32, 8>;
    for (var k = 0u; k < 8u; k++) {
        let corner = vec3f(f32(k & 1u), f32((k >> 1u) & 1u), f32((k >> 2u) & 1u));
        r[k] = dot(slope(i + corner), f - corner);
    }
    let front = mix(mix(r[0], r[1], w.x), mix(r[2], r[3], w.x), w.y);
    let back = mix(mix(r[4], r[5], w.x), mix(r[6], r[7], w.x), w.y);
    return mix(front, back, w.z);
}

fn waves(p: vec3f) -> f32 {
    return perlin(p) + 0.5 * perlin(p * 2.0) + 0.25 * perlin(p * 4.0);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    var move_by: vec2f;
    if rows[3].z > 0.5 {
        let c = read(picture_1, clamp(in.uv, rows[1].xy + rows[2].xy, rows[1].zw - rows[2].xy));
        move_by = mix(HALF, seen(c), c.a).rg - 0.5;
    } else {
        let q = (in.uv - rows[4].xy) * rows[3].xy / rows[0].z;
        let evolution = rows[0].w;
        move_by = vec2f(waves(vec3f(q + 100.0, evolution)), waves(vec3f(q + 250.0, evolution + 37.0))) * 0.6;
    }
    return read_edge(picture_0, in.uv - move_by * 2.0 * rows[0].xy, rows[1], rows[2]);
}
