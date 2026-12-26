// Two frames beside this one in one picture.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(read(picture_0, in.uv).xy, read(picture_1, in.uv).xy);
}
