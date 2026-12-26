// How far another frame (1) is from this one (0), measured in the noise there is at this brightness, which is read from a
// softened picture (2). x: all of it, squared. yzw: with its sign, so that noise goes away in an average and what has
// really changed does not.
const SHARES: vec3f = vec3f(0.6, 0.2, 0.2);

@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let noise = max(noise_at(textureLoad(picture_2, at, 0).x), vec3f(1e-9));
    let apart = (textureLoad(picture_1, at, 0).xyz - textureLoad(picture_0, at, 0).xyz) / sqrt(2.0 * noise);
    let held = clamp(apart, vec3f(-60.0), vec3f(60.0));
    return vec4f(dot(held * held, SHARES), held);
}
