// One direction of a Gaussian blur. row 0: direction in uv, sigma in texels, edges (0 extend, 1 mirror, 2 nothing out
// there and the blur runs on, 3 nothing out there and it is cut). row 1: the layer's area in uv. row 2: half a texel
// in uv, blur display values.
fn sample(at: vec2f) -> vec4f {
    let edges = u32(rows[0].w);
    let low = rows[1].xy;
    let high = rows[1].zw;
    var uv = at;
    if edges == 2u {
        if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) { return vec4f(0.0); }
    } else {
        if edges == 1u {
            let q = (uv - low) / (high - low);
            uv = low + (1.0 - abs(1.0 - (q - 2.0 * floor(q / 2.0)))) * (high - low);
        }
        if edges == 3u && (any(uv < low) || any(uv > high)) { return vec4f(0.0); }
        uv = clamp(uv, low + rows[2].xy, high - rows[2].xy);
    }
    let c = read(picture_0, uv);
    if rows[2].z > 0.5 {
        return vec4f(pow(max(c.rgb, vec3f(0.0)), vec3f(1.0 / 2.2)), c.a);
    }
    return c;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    if u32(rows[0].w) != 2u && (any(in.uv < rows[1].xy) || any(in.uv > rows[1].zw)) {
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
    if rows[2].z > 0.5 {
        return vec4f(pow(max(sum.rgb, vec3f(0.0)), vec3f(2.2)), sum.a);
    }
    return sum;
}
