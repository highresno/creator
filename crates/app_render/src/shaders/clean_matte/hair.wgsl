// The matte with the edge that was found. Pictures: the layer, the planes of `guide`, zones.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(picture_1));
    var plane = vec4f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            plane += read(picture_1, in.uv + vec2f(f32(x), f32(y)) * texel) / 25.0;
        }
    }
    let c = read(picture_0, in.uv);
    let zones = read(picture_2, in.uv);
    let found = clamp((dot(without_alpha(c), plane.rgb) + plane.a - 0.03) / 0.94, 0.0, 1.0);
    // What is half there far from the edge stays as it was, and so does all where the layer has no picture.
    let near = (1.0 - zones.r) * (1.0 - zones.g) * clamp(c.a, 0.0, 1.0);
    return vec4f(mix(zones.a, found, near));
}
