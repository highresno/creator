// row 0: how wide what is between in and out stays.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(clamp((read(picture_0, in.uv).a - 0.5) / rows[0].x + 0.5, 0.0, 1.0));
}
