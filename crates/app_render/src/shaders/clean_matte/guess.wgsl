// How much of each texel is in, by its colour. Pictures: the layer, the numbers of `line`, how sure, zones.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let line = read(picture_1, in.uv);
    let zones = read(picture_3, in.uv);
    let by_color = clamp(dot(without_alpha(c), line.rgb) + line.a, 0.0, 1.0);
    var is = mix(zones.a, by_color, read(picture_2, in.uv).a);
    is *= max(zones.b, step(0.5, zones.a));
    is = select(is, 1.0, zones.r > 0.5);
    is = select(is, 0.0, zones.g > 0.5);
    return vec4f(is);
}
