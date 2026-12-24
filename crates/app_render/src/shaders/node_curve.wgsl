// A number through a curve. picture_1: the curve in steps from 0 to 1. Past its ends it stays as it is there.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let size = f32(textureDimensions(picture_1).x);
    let at = (clamp(number_of(c), 0.0, 1.0) * (size - 1.0) + 0.5) / size;
    return lit(vec3f(read(picture_1, vec2f(at, 0.5)).r), c.a);
}
