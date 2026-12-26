// How much of the other frame is like this one, looked at in every eighth texel each way. Its average says whether they
// are from the same take.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(likeness(texel_of(picture_0, vec2i(in.texel.xy) * 8 + 4)));
}
