// A picture cut by a mask that lies right over it.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return read(picture_0, in.uv) * read(picture_1, in.uv).a;
}
