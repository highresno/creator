// What every effect ends with: its blend mode, how much of it there is, and its mask. row 0: amount, blend mode, has a
// mask (picture_2, its alpha), how it meets what is below (Laid: 0 instead, 1 over, 2 over and only inside it).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let before = read(picture_0, in.uv);
    var after = read(picture_1, in.uv);
    if u32(rows[0].y) > 0u || rows[0].w > 0.5 {
        after = blend_over(u32(rows[0].y), before, after);
    }
    if rows[0].w > 1.5 {
        after = vec4f(after.rgb - read(picture_1, in.uv).rgb * (1.0 - before.a), before.a);
    }
    var amount = rows[0].x;
    if rows[0].z > 0.5 {
        amount *= read(picture_2, in.uv).a;
    }
    return mix(before, after, amount);
}
