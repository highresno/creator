// The averages around a texel, one way at a time: x over five, yzw over seven. row 22 xy: which way.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let way = vec2i(rows[22].xy);
    var near = 0.0;
    var far = vec3f(0.0);
    for (var i = -3; i <= 3; i++) {
        let there = texel_of(picture_0, at + way * i);
        near += select(0.0, there.x, abs(i) <= 2);
        far += there.yzw;
    }
    return vec4f(near / 5.0, far / 7.0);
}
