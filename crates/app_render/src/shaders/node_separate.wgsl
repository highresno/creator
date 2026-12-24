// One part of a color as grey. row 0: which part (3 = alpha), hue, saturation and value instead of red, green and blue.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let part = u32(rows[0].x);
    if part == 3u {
        return lit(vec3f(c.a), 1.0);
    }
    let color = select(seen(c), to_hsv(seen(c)), rows[0].y > 0.5);
    return lit(vec3f(color[part]), c.a);
}
