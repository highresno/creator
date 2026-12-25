// The highest or the lowest alpha along a line, with the colour it has where that is nearest. row 0: the line in uv, steps each way,
// lowest.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var best = read(picture_0, in.uv);
    let steps = i32(rows[0].z);
    for (var i = 2; i <= 2 * steps + 1; i++) {
        let far = f32(i / 2) * select(1.0, -1.0, (i & 1) == 1);
        let c = read(picture_0, in.uv + rows[0].xy * far / f32(steps));
        // More than a trace: else the last bit of a number takes the colour from far away.
        if select(c.a - best.a, best.a - c.a, rows[0].w > 0.5) > 0.001 {
            best = c;
        }
    }
    return best;
}
