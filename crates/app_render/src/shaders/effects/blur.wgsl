// One direction of a Gaussian blur. row 0: direction in uv, sigma in texels, blur display values. 1, 2: as in read_edge.
fn sample(at: vec2f) -> vec4f {
    let c = read_edge(picture_0, at, rows[1], rows[2]);
    return select(c, bent(c, 1.0 / 2.2), rows[0].w > 0.5);
}

// The colour is bent by itself, without the alpha it is multiplied with.
fn bent(c: vec4f, power: f32) -> vec4f {
    return vec4f(pow(max(without_alpha(c), ZERO), vec3f(power)) * c.a, c.a);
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
    return select(sum, bent(sum, 2.2), rows[0].w > 0.5);
}
