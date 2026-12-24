// Three numbers as a color, and one as its alpha. row 2: they are hue, saturation and value.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let n = numbers_at(in.uv);
    let color = select(n.rgb, from_hsv(n.rgb), rows[2].x > 0.5);
    let share = clamp(n.a, 0.0, 1.0);
    if rows[1].a > 0.5 {
        return lit(color, share);
    }
    return lit(color, alpha_at(in.uv) * share);
}
