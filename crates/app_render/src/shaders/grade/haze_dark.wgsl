// Four times smaller: the darkest colour of each texel held up against the haze, and how bright it is. Haze lifts the dark.
// row 0: the haze.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(picture_0));
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            sum += clamp(read(picture_0, in.uv + (vec2f(f32(x), f32(y)) - 1.5) * texel), vec4f(0.0), vec4f(1.0));
        }
    }
    let d = seen(sum / 16.0);
    let q = d / rows[0].rgb;
    // Nothing is not dark.
    let dark = select(1.0, min(q.r, min(q.g, q.b)), sum.a > 0.0);
    return vec4f(dark, light_of(d), 0.0, sum.a / 16.0);
}
