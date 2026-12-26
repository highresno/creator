// The matte with the edge a model has found. Pictures: the layer, that edge, zones.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let zones = read(picture_2, in.uv);
    // It is never quite sure of all or nothing.
    let found = clamp((read(picture_1, in.uv).a - 0.03) / 0.94, 0.0, 1.0);
    // What is half there far from the edge stays as it was, and so does all where the layer has no picture.
    let near = (1.0 - zones.r) * (1.0 - zones.g) * clamp(read(picture_0, in.uv).a, 0.0, 1.0);
    return vec4f(mix(zones.a, found, near));
}
