// row 0: colour, alpha. 1: the layer in uv. Alpha is only turned around inside the layer.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = select(seen(c), 1.0 - seen(c), rows[0].x > 0.5);
    let alpha = select(c.a, 1.0 - c.a, fills(in.uv, rows[1]) && rows[0].y > 0.5);
    return lit(d, alpha);
}
