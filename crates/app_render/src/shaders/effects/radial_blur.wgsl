// Towards a centre or around it. row 0: the centre in uv, what the texture covers in pixels. 1, 2: as in read_edge.
// 3: how far (an angle, or the logarithm of a scale), around, how many steps.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let q = (in.uv - rows[0].xy) * rows[0].zw;
    let steps = i32(rows[3].z);
    var sum = vec4f(0.0);
    for (var i = 0; i < steps; i++) {
        let far = ((f32(i) + 0.5) / f32(steps) - 0.5) * rows[3].x;
        var p = q * exp(far);
        if rows[3].y > 0.5 {
            p = vec2f(q.x * cos(far) - q.y * sin(far), q.x * sin(far) + q.y * cos(far));
        }
        sum += read_edge(picture_0, rows[0].xy + p / rows[0].zw, rows[1], rows[2]);
    }
    return sum / f32(steps);
}
