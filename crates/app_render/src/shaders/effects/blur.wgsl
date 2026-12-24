// One direction of a Gaussian blur. row 0: direction in uv, sigma in texels, blur display values. 1, 2: as in read_edge.
fn sample(at: vec2f) -> vec4f {
    let c = read_edge(picture_0, at, rows[1], rows[2]);
    if rows[0].w > 0.5 {
        return vec4f(pow(max(c.rgb, ZERO), vec3f(1.0 / 2.2)), c.a);
    }
    return c;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let sigma = rows[0].z;
    let reach = i32(ceil(sigma * 3.5));
    var sum = vec4f(0.0);
    var weights = 0.0;
    for (var i = -reach; i <= reach; i++) {
        let far = f32(i);
        let weight = exp(-0.5 * far * far / (sigma * sigma));
        sum += sample(in.uv + rows[0].xy * far) * weight;
        weights += weight;
    }
    sum /= weights;
    if rows[0].w > 0.5 {
        return vec4f(pow(max(sum.rgb, ZERO), vec3f(2.2)), sum.a);
    }
    return sum;
}
