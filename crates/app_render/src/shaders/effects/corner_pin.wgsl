// rows 0-2: from the new picture to the old, both counted in the layer (0..1). 3: the layer in uv. 4: where the old
// picture ends, counted in the layer.
fn source(uv: vec2f) -> vec3f {
    let p = vec3f((uv - rows[3].xy) / (rows[3].zw - rows[3].xy), 1.0);
    return vec3f(dot(rows[0].xyz, p), dot(rows[1].xyz, p), dot(rows[2].xyz, p));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let q = source(in.uv);
    let at = q.xy / max(q.z, 1e-6);
    let across = dpdx(at);
    let down = dpdy(at);
    let step = max(abs(across) + abs(down), vec2f(1e-6));
    if q.z <= 1e-6 {
        return vec4f(0.0);
    }
    let inside = clamp(min(at - rows[4].xy, rows[4].zw - at) / step + 0.5, vec2f(0.0), vec2f(1.0));
    let size = rows[3].zw - rows[3].xy;
    // The middle of the outermost texels: past them it fades to nothing, and the edge is made by `inside`.
    let half_texel = 0.5 / (vec2f(textureDimensions(picture_0)) * size);
    var sum = vec4f(0.0);
    for (var i = 0; i < 4; i++) {
        let part = vec2f(f32(i & 1), f32(i >> 1u)) * 0.5 - 0.25;
        let place = clamp(at + across * part.x + down * part.y, rows[4].xy + half_texel, rows[4].zw - half_texel);
        sum += read(picture_0, rows[3].xy + place * size);
    }
    return sum * 0.25 * inside.x * inside.y;
}
