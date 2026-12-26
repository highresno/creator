// What a hole or a speck is found from: r = the matte made smaller (0), g = made larger (1), b = as it is (2).
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(read(picture_0, in.uv).a, read(picture_1, in.uv).a, read(picture_2, in.uv).a, 1.0);
}
