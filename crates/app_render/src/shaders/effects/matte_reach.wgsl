// The highest or the lowest alpha along a line, with the colour it has there. row 0: the line in uv, steps each way,
// lowest.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var best = read(picture_0, in.uv);
    let steps = i32(rows[0].z);
    for (var i = -steps; i <= steps; i++) {
        let c = read(picture_0, in.uv + rows[0].xy * f32(i) / f32(max(steps, 1)));
        if select(c.a > best.a, best.a > c.a, rows[0].w > 0.5) {
            best = c;
        }
    }
    return best;
}
