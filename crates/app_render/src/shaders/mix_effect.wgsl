// What every effect ends with: its blend mode, and how much of it there is. row 0: amount, blend mode.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let before = read(picture_0, in.uv);
    var after = read(picture_1, in.uv);
    if u32(rows[0].y) > 0u {
        after = blend_over(u32(rows[0].y), before, after);
    }
    return mix(before, after, rows[0].x);
}
