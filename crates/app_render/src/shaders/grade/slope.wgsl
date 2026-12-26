// The straight line that fits best around each texel: flat where there is little difference, steep at an edge.
// row 0: how much difference counts as an edge.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let m = c.rg / max(c.a, 1e-5);
    let spread = max(m.g - m.r * m.r, 0.0);
    let k = spread / (spread + rows[0].x);
    return vec4f(k, m.r * (1.0 - k), 0.0, 1.0) * c.a;
}
