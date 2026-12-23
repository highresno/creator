// The finished picture for the screen: display values, still premultiplied.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(to_display(without_alpha(c)) * c.a, c.a);
}
