// What a frame beside this one says of each texel. Pictures: the layer now, the layer then, how far each square has moved, how
// much was there then. row 0: the side of a square. x = how much was there, y = how sure it is that this is the same thing.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(picture_0));
    let square = vec2i(in.uv * size) / i32(rows[0].x);
    let moved = textureLoad(picture_2, min(square, vec2i(textureDimensions(picture_2)) - 1), 0).xy / size;
    let there = in.uv + moved;
    if any(there < vec2f(0.0)) || any(there > vec2f(1.0)) {
        return vec4f(0.0);
    }
    var apart = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let step = vec2f(f32(x), f32(y)) / size;
            let far = abs(seen(read(picture_0, in.uv + step)) - seen(read(picture_1, there + step)));
            apart += max(far.r, max(far.g, far.b)) / 25.0;
        }
    }
    return vec4f(read(picture_3, there).a, 1.0 - smoothstep(0.04, 0.14, apart), 0.0, 0.0);
}
