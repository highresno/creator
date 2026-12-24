// What every effect ends with: its blend mode, how much of it there is, and its mask. row 0: amount, blend mode, has a
// mask (picture_2, its alpha), Normal is laid over instead of taking its place (the Blend node).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let before = read(picture_0, in.uv);
    var after = read(picture_1, in.uv);
    if u32(rows[0].y) > 0u || rows[0].w > 0.5 {
        after = blend_over(u32(rows[0].y), before, after);
    }
    var amount = rows[0].x;
    if rows[0].z > 0.5 {
        amount *= read(picture_2, in.uv).a;
    }
    return mix(before, after, amount);
}
