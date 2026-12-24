// Numbers as the alpha of a mask. rows 0 and 1: see number_in_map.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return vec4f(clamp(number_in_map(picture_0, in.uv, rows[0], rows[1]), 0.0, 1.0));
}
