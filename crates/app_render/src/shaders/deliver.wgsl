// The finished picture for a film, 16 bits each. row 0: the comp's view, how light becomes numbers (0 as the screen, 1 PQ,
// 2 HLG), on black instead of see-through. rows 1-3: from Rec.709 to the primaries of the film.
fn pq(light: vec3f) -> vec3f {
    let part = pow(light * 0.0203, vec3f(2610.0 / 16384.0));
    return pow((0.8359375 + 18.8515625 * part) / (1.0 + 18.6875 * part), vec3f(2523.0 / 32.0));
}

fn hlg(light: vec3f) -> vec3f {
    let scene = light * 0.26496256;
    let bright = 0.17883277 * log(max(12.0 * scene - 0.28466892, vec3f(1e-6))) + 0.55991073;
    return select(bright, sqrt(3.0 * scene), scene <= vec3f(1.0 / 12.0));
}

@fragment
fn main(in: At) -> @location(0) vec4u {
    let c = textureLoad(picture_0, vec2i(in.texel.xy), 0);
    let is_solid = rows[0].z > 0.5;
    var color = without_alpha(c);
    if is_solid {
        color = c.rgb;
    }
    let how = u32(rows[0].y);
    if how == 0u && rows[0].x > 0.5 {
        color = to_light(viewed(rows[0].x, color));
    }
    color = max(vec3f(dot(rows[1].xyz, color), dot(rows[2].xyz, color), dot(rows[3].xyz, color)), vec3f(0.0));
    switch how {
        case 1u: { color = pq(color); }
        case 2u: { color = hlg(color); }
        default: { color = to_display(color); }
    }
    let alpha = select(clamp(c.a, 0.0, 1.0), 1.0, is_solid);
    return vec4u(clamp(vec4f(color, alpha), vec4f(0.0), vec4f(1.0)) * 65535.0 + 0.5);
}
