// How bright it is as he sees it.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(min(light_of(seen(max(c, vec4f(0.0)))), 1.0), 0.0, 0.0, 1.0) * c.a;
}
