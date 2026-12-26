// The detail of one size (0, without what is in the next smaller picture 1) on what is clean of it already (2).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let here = textureLoad(picture_0, at, 0);
    return vec4f(here.xyz - from_half(picture_1, at).xyz + from_half(picture_2, at).xyz, here.a);
}
