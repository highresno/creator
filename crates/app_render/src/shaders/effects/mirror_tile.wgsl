// row 0: tiles, offset. 1, 2: as in read_edge. 3: a texel in uv, mirror.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if !is_inside(in.uv, rows[1]) {
        return vec4f(0.0);
    }
    let size = rows[1].zw - rows[1].xy;
    var sum = vec4f(0.0);
    for (var i = 0; i < 16; i++) {
        let part = (vec2f(f32(i % 4), f32(i / 4)) + 0.5) / 4.0 - 0.5;
        let middle = (rows[1].xy + rows[1].zw) / 2.0;
        var q = (in.uv + part * rows[3].xy - middle) / size * rows[0].xy + 0.5 - rows[0].zw;
        q = select(fract(q), mirrored(q), rows[3].z > 0.5);
        sum += read(picture_0, clamp(rows[1].xy + q * size, rows[1].xy + rows[2].xy, rows[1].zw - rows[2].xy));
    }
    return sum / 16.0;
}
