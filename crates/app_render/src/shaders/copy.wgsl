@fragment
fn main(in: At) -> @location(0) vec4f {
    return read(picture_0, in.uv);
}
