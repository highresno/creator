// picture_0 with the alpha of picture_1. Where it grew it has the colour it grew from.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let m = read(picture_1, in.uv);
    let own = without_alpha(c);
    let grown = select(own, without_alpha(m), m.a > 1e-4);
    return vec4f(mix(grown, own, clamp(c.a, 0.0, 1.0)) * m.a, m.a);
}
