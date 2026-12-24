// On light itself. row 0: times, for red, green and blue.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(c.rgb * rows[0].rgb, c.a);
}
