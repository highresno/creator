// rows 0-2: the layer in uv, sizes and turn (spot). 3: the size of a check, a texel in pixels. 4, 5: the two colours.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if !is_inside(in.uv, rows[0]) {
        return vec4f(0.0);
    }
    let p = spot(in.uv, rows[0], rows[1], rows[2]) / rows[3].xy;
    // The average over one texel, so the edges are smooth and far away it becomes one even colour.
    let w = max((abs(rows[2].z) + abs(rows[2].w)) * rows[3].z / rows[3].xy, vec2f(1e-6));
    let ends = abs(fract((p - 0.5 * w) * 0.5) - 0.5) - abs(fract((p + 0.5 * w) * 0.5) - 0.5);
    let t = 2.0 * ends / w;
    return mix(lit(rows[4].rgb, rows[4].a), lit(rows[5].rgb, rows[5].a), clamp(0.5 - 0.5 * t.x * t.y, 0.0, 1.0));
}
