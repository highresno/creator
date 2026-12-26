// The average of the frames so far (0) with one more (1), as much of it as fits (2). Of another take there is nothing (3).
// a = how many frames are in it.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let so_far = textureLoad(picture_0, at, 0);
    let same_take = smoothstep(0.08, 0.2, textureLoad(picture_3, vec2i(0), 0).x);
    let weight = likeness(textureLoad(picture_2, at, 0)) * same_take;
    let all = so_far.a + weight;
    return vec4f((so_far.rgb * so_far.a + textureLoad(picture_1, at, 0).rgb * weight) / all, all);
}
