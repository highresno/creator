// r = surely inside (0), g = surely outside (1), b = how much the picture is believed, less the farther out (2), a = the matte (3).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let out = 1.0 - read(picture_1, in.uv).a;
    return vec4f(read(picture_0, in.uv).a, out, read(picture_2, in.uv).a, read(picture_3, in.uv).a);
}
