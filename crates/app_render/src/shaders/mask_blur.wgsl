// A mask gets a soft edge, one direction at a time. row 0: one texel along in uv, sigma in texels.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let sigma = rows[0].z;
    let reach = i32(ceil(sigma * 3.0));
    var sum = 0.0;
    var weights = 0.0;
    for (var i = -reach; i <= reach; i++) {
        let weight = exp(-0.5 * f32(i * i) / (sigma * sigma));
        sum += read(picture_0, in.uv + rows[0].xy * f32(i)).a * weight;
        weights += weight;
    }
    return vec4f(sum / weights);
}
