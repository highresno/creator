// row 0: from min, from max, to min, to max. 1: how it goes between them, steps, clamp.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return lit(ranged(seen(c), rows[0], rows[1]), c.a);
}
