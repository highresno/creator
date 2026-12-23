// The colours of picture_1 inside the shape of picture_0.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let alpha = read(picture_0, in.uv).a;
    return vec4f(without_alpha(read(picture_1, in.uv)) * alpha, alpha);
}
