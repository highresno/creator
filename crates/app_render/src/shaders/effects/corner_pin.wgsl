// rows 0-2: from a pixel of the layer to where its picture came from. 3: where the new texture starts and what it covers.
// 4: the same for the old one.
fn source(uv: vec2f) -> vec3f {
    let p = vec3f(rows[3].xy + uv * rows[3].zw, 1.0);
    return vec3f(dot(rows[0].xyz, p), dot(rows[1].xyz, p), dot(rows[2].xyz, p));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let q = source(in.uv);
    let at = (q.xy / max(q.z, 1e-6) - rows[4].xy) / rows[4].zw;
    let across = dpdx(at);
    let down = dpdy(at);
    let step = max(abs(across) + abs(down), vec2f(1e-6));
    if q.z <= 1e-6 {
        return vec4f(0.0);
    }
    let inside = clamp(min(at, 1.0 - at) / step + 0.5, vec2f(0.0), vec2f(1.0));
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        let part = vec2f(f32(i & 1), f32(i >> 1u)) * 0.5 - 0.25;
        sum += read(picture_0, at + across * part.x + down * part.y);
    }
    return sum * 0.25 * inside.x * inside.y;
}
