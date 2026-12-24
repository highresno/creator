// row 0: hue as a part of a whole turn, saturation, vibrance, lightness.
fn turned(d: vec3f, by: f32) -> vec3f {
    let top = max(max(d.r, d.g), max(d.b, 1.0));
    let c = max(d, ZERO) / top;
    let high = max(c.r, max(c.g, c.b));
    let wide = saturation_of(c);
    if wide <= 0.0 {
        return d;
    }
    var hue = (c.r - c.g) / wide + 4.0;
    if high == c.r {
        hue = (c.g - c.b) / wide;
    } else if high == c.g {
        hue = (c.b - c.r) / wide + 2.0;
    }
    let k = vec3f(5.0, 3.0, 1.0) + hue + by * 6.0;
    let m = k - 6.0 * floor(k / 6.0);
    return (high - wide * max(ZERO, min(min(m, 4.0 - m), ONE))) * top;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let before = seen(c);
    var d = before;
    if rows[0].x != 0.0 {
        d = turned(d, rows[0].x);
    }
    let wide = clamp(saturation_of(d), 0.0, 1.0);
    d = mix(vec3f(light_of(d)), d, rows[0].y * (1.0 + rows[0].z * (1.0 - wide)));
    if rows[0].w < 0.0 {
        d *= 1.0 + rows[0].w;
    } else {
        d += (1.0 - min(d, ONE)) * rows[0].w;
    }
    return lit(max(d, min(before, ZERO)), c.a);
}
