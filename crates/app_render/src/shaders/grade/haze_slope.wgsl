@fragment
fn main(in: At) -> @location(0) vec4f {
    let m = read(picture_0, in.uv);
    let k = (m.a - m.r * m.b) / (max(m.g - m.r * m.r, 0.0) + 0.001);
    return vec4f(k, m.b - k * m.r, 0.0, 1.0);
}
