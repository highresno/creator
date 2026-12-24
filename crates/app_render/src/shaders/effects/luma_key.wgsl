// row 0: low, high, invert.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    var wide = rows[0].y - rows[0].x;
    if abs(wide) < 1e-4 {
        wide = 1e-4;
    }
    let alpha = clamp((light_of(seen(c)) - rows[0].x) / wide, 0.0, 1.0);
    return c * select(alpha, 1.0 - alpha, rows[0].z > 0.5);
}
