// row 0: tiles, offset. 1, 2: as in read_edge. 3: a texel in uv, mirror.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if !fills(in.uv, rows[1]) {
        return vec4f(0.0);
    }
    let size = rows[1].zw - rows[1].xy;
    let middle = (rows[1].xy + rows[1].zw) / 2.0;
    let step = rows[3].xy / size * rows[0].xy;
    let q = (in.uv - middle) / size * rows[0].xy + 0.5 - rows[0].zw;
    // Which tiles the texel lies in, and what it takes from each: only as much apart as the picture is made smaller.
    let apart = step * spread(step * size * vec2f(textureDimensions(picture_0)));
    var sum = vec4f(0.0);
    for (var i = 0; i < 16; i++) {
        let part = (vec2f(f32(i % 4), f32(i / 4)) + 0.5) / 4.0 - 0.5;
        let tile = floor(q + part * step);
        var at = clamp(q + part * apart - tile, vec2f(0.0), vec2f(1.0));
        at = select(at, mirrored(at + tile), rows[3].z > 0.5);
        sum += read(picture_0, clamp(rows[1].xy + at * size, rows[1].xy + rows[2].xy, rows[1].zw - rows[2].xy));
    }
    return sum / 16.0;
}
