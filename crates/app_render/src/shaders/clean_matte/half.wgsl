// More in than out.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(select(0.0, 1.0, read(picture_0, in.uv).a > 0.5));
}
