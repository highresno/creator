// Soft highlights, for a film that came as it is so that Grade could reach all of its light.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(softened(without_alpha(c)) * c.a, c.a);
}
