// What is left of the detail after `clean` (0) goes where it is no more than noise, and the rest lies on what is clean
// already in the next smaller picture (2). 1 = `guide`, 3 = the next smaller picture as it was. row 22 as in `clean`.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let was = textureLoad(picture_1, at, 0);
    let base = from_half(picture_2, at).xyz;
    let share = rows[LEVELS + i32(rows[22].x)].xyz;
    let noise = noise_at(from_half(picture_3, at).x) * share / max(was.a, 1.0);
    let much = rows[22].yzz;
    let here = textureLoad(picture_0, at, 0);
    var strength = vec3f(0.0);
    for (var i = 0; i < 9; i++) {
        let there = texel_of(picture_0, at + vec2i(i % 3 - 1, i / 3 - 1)).xyz;
        strength += there * there / 9.0;
    }
    let left = noise * here.a * 0.6 * much * much;
    let clean = here.xyz * max(strength - left, vec3f(0.0)) / max(strength, vec3f(1e-12));
    return vec4f(base + mix(was.xyz - base, clean, min(much, vec3f(1.0))), was.a);
}
