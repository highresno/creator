// What a model gets: the layer (0) as he sees it, and in alpha 1 where it is surely in, 0 where it is surely out, half
// between. 1 = zones.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let zones = read(picture_1, in.uv);
    let known = select(select(0.5, 0.0, zones.g > 0.5), 1.0, zones.r > 0.5);
    return vec4f(clamp(seen(read(picture_0, in.uv)), vec3f(0.0), vec3f(1.0)), known);
}
