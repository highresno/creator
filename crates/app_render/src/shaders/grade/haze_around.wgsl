// The lowest or the highest around each texel, one way at a time. row 0: one texel in uv, how far, 1 = lowest, -1 = highest.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let far = i32(rows[0].z);
    var most = 1e9;
    for (var i = -far; i <= far; i++) {
        most = min(most, rows[0].w * read(picture_0, in.uv + rows[0].xy * f32(i)).r);
    }
    return vec4f(rows[0].w * most, c.gba);
}
