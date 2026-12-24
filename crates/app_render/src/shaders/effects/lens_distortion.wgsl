// row 0: bend, dispersion, how much of the bend is taken back so the frame is full, half the diagonal. 1, 2: as in
// read_edge. 3: what the texture covers in pixels.
fn bent(q: vec2f, bend: f32) -> vec2f {
    let far = dot(q, q);
    if bend < 0.0 {
        return q / (1.0 - bend * far);
    }
    return q * (1.0 + bend * far) / (1.0 + bend * rows[0].z);
}

fn at(q: vec2f, bend: f32) -> vec4f {
    let middle = (rows[1].xy + rows[1].zw) / 2.0;
    return read_edge(picture_0, middle + bent(q, bend) * rows[0].w / rows[3].xy, rows[1], rows[2]);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let q = (in.uv - (rows[1].xy + rows[1].zw) / 2.0) * rows[3].xy / rows[0].w;
    if rows[0].y <= 0.0 {
        return at(q, rows[0].x);
    }
    // Red is bent the least and blue the most.
    var sum = vec4f(0.0);
    var weights = ZERO;
    for (var i = 0; i < 16; i++) {
        let t = (f32(i) + 0.5) / 16.0;
        let weight = max(ZERO, 1.0 - abs(t - vec3f(0.0, 0.5, 1.0)) * 2.0);
        let c = at(q, rows[0].x + rows[0].y * (t - 0.5) * 0.4);
        sum += vec4f(c.rgb * weight, c.a);
        weights += weight;
    }
    return vec4f(sum.rgb / weights, sum.a / 16.0);
}
