// On light itself. row 0: how many times more light, offset, one over gamma.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = without_alpha(c) * rows[0].x + rows[0].y;
    return vec4f(sign(d) * pow(abs(d), vec3f(rows[0].z)) * c.a, c.a);
}
