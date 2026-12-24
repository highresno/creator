// Along a line. row 0: the line in uv, how many steps. 1, 2: as in read_edge.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let steps = i32(rows[0].z);
    var sum = vec4f(0.0);
    for (var i = 0; i < steps; i++) {
        let far = (f32(i) + 0.5) / f32(steps) - 0.5;
        sum += read_edge(picture_0, in.uv + rows[0].xy * far, rows[1], rows[2]);
    }
    return sum / f32(steps);
}
