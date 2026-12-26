// Something filmed on black: as much is there as its brightest colour, and the black goes out of the colours. Over black it
// looks as before to the last bit.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = max(read(picture_0, in.uv), vec4f(0.0));
    return vec4f(c.rgb, min(max(c.r, max(c.g, c.b)), c.a));
}
