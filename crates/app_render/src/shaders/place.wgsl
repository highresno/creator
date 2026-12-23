// A picture put into a larger one. row 0: where it starts and how much it covers, in uv of the new one.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let uv = (in.uv - rows[0].xy) / rows[0].zw;
    let inside = all(uv >= vec2f(0.0)) && all(uv <= vec2f(1.0));
    return select(vec4f(0.0), read(picture_0, uv), inside);
}
