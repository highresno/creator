// row 0: strength, balance, which channel the spill is.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return lit(without_spill(seen(c), u32(rows[0].z), rows[0].y, rows[0].x), c.a);
}
