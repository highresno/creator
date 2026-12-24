// Map Range (effects/map_range.wgsl) with numbers from pictures: from lowest, from highest, to lowest, to highest.
// picture_1: what is mapped. row 2: the way between, steps, clamp.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_1, in.uv);
    return lit(ranged(seen(c), numbers_at(in.uv), rows[2]), c.a);
}
