// row 0: added, and times around middle grey.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return lit((seen(c) - 0.5) * rows[0].y + 0.5 + rows[0].x, c.a);
}
