// Light laid on a picture: picture_1 on picture_0. Where there was nothing, it is as much there as it is bright.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let light = read(picture_1, in.uv).rgb;
    let cover = clamp(max(light.r, max(light.g, light.b)), 0.0, 1.0);
    return vec4f(c.rgb + light, c.a + (1.0 - c.a) * cover);
}
