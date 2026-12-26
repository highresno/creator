// For a guided filter, four times smaller: how bright it is, and the square of that, both multiplied with alpha so that
// what is empty does not count. row 0: 0 = in stops, 1 = as he sees it.
fn bright(c: vec4f) -> f32 {
    let light = without_alpha(c);
    return select(stops(light), min(light_of(open_display(max(light, ZERO))), 1.0), rows[0].x > 0.5);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(picture_0));
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let c = read(picture_0, in.uv + (vec2f(f32(x), f32(y)) - 1.5) * texel);
            let b = bright(c);
            sum += vec4f(b, b * b, 0.0, 1.0) * c.a;
        }
    }
    return sum / 16.0;
}
