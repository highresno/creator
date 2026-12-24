// The finished picture for the screen: display values, still premultiplied. row 0: the comp's view.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(viewed(rows[0].x, without_alpha(c)) * c.a, c.a);
}
