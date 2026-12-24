// row 0: the middle of the layer and the size of a block, in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let block = rows[0].zw;
    let middle = rows[0].xy + (floor((in.uv - rows[0].xy) / block) + 0.5) * block;
    var sum = vec4f(0.0);
    for (var i = 0; i < 64; i++) {
        let part = (vec2f(f32(i % 8), f32(i / 8)) + 0.5) / 8.0 - 0.5;
        sum += read(picture_0, middle + part * block);
    }
    return sum / 64.0;
}
