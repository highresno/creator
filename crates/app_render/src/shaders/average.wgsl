// Four pictures of the same, each a part of a texel beside the others.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let first = textureLoad(picture_0, at, 0) + textureLoad(picture_1, at, 0);
    return (first + textureLoad(picture_2, at, 0) + textureLoad(picture_3, at, 0)) / 4.0;
}
