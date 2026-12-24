// How bright a texel is picks its colour from picture_1, which holds display values.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let size = f32(textureDimensions(picture_1).x);
    let at = clamp(light_of(seen(c)), 0.0, 1.0) * (size - 1.0);
    let ink = textureLoad(picture_1, vec2i(i32(at + 0.5), 0), 0);
    return lit(ink.rgb, c.a * ink.a);
}
