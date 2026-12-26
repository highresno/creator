// The layer as it is without anything cutting it (0), with the colours it has now (1) wherever something of it is left.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let whole = read(picture_0, in.uv);
    let now = read(picture_1, in.uv);
    let a = clamp(max(whole.a, now.a), 0.0, 1.0);
    return vec4f(mix(without_alpha(whole), without_alpha(now), smoothstep(0.0, 0.05, now.a)) * a, a);
}
