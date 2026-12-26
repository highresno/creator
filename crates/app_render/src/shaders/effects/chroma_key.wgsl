// How much of the screen's colour is in a texel against how much there is in the key colour, so glass, hair and motion
// blur become half see-through. row 0: key colour. 1: gain, balance, despill, which channel the screen is. 2: clip black,
// clip white, show the matte, cut nothing.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let screen = u32(rows[1].w);
    var d = seen(c);
    let full = max(rows[0][screen] - rest_of(rows[0].rgb, screen, rows[1].y), 0.02);
    let share = (d[screen] - rest_of(d, screen, rows[1].y)) / full;
    let kept = 1.0 - clamp(share * rows[1].x, 0.0, 1.0);
    let alpha = clamp((kept - rows[2].x) / max(rows[2].y - rows[2].x, 1e-4), 0.0, 1.0);
    if rows[2].z > 0.5 {
        return lit(vec3f(alpha), c.a);
    }
    // For what cleans the matte later: its colours, with nothing gone.
    if rows[2].w > 0.5 {
        return lit(without_spill(d, screen, rows[1].y, rows[1].z), c.a);
    }
    return lit(without_spill(d, screen, rows[1].y, rows[1].z), c.a) * alpha;
}
