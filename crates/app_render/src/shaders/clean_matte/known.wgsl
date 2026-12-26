// The colours of the layer (0) where a zone (1) is sure, ready to be spread. row 0: outside, squared.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let zones = read(picture_1, in.uv);
    let sure = select(zones.r, zones.g, rows[0].x > 0.5) * c.a;
    let d = clamp(without_alpha(c), vec3f(0.0), vec3f(8.0));
    return vec4f(select(d, d * d, rows[0].y > 0.5) * sure, sure);
}
