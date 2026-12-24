// The picture with three sizes of its own light added. row 0: colour and intensity.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let light = (read(picture_1, in.uv) + read(picture_2, in.uv) + read(picture_3, in.uv)).rgb / 3.0;
    let glow = light * open_light(rows[0].rgb) * rows[0].w;
    let cover = clamp(max(glow.r, max(glow.g, glow.b)), 0.0, 1.0);
    return vec4f(c.rgb + glow, c.a + (1.0 - c.a) * cover);
}
