// Squares cut out of a frame (0), spread evenly over it and side by side. row 22: the side of a square, how many across
// and down.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let side = i32(rows[22].x);
    let many = vec2f(rows[22].yz);
    let square = vec2f(at / side);
    let room = max(vec2f(textureDimensions(picture_0)) - f32(side), vec2f(0.0));
    return texel_of(picture_0, vec2i(floor(room * (square + 0.5) / many)) + at % side);
}
