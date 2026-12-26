// A cutout in one colour. row 0: the colour, in light.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(rows[0].rgb, 1.0) * read(picture_0, in.uv).a;
}
