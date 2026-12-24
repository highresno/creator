// picture_1: red, green, blue and all, for 0..1 from left to right. Light above white is kept on top.
fn line(x: f32) -> vec4f {
    let size = f32(textureDimensions(picture_1).x);
    return read(picture_1, vec2f((clamp(x, 0.0, 1.0) * (size - 1.0) + 0.5) / size, 0.5));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = seen(c);
    let all = vec3f(line(d.r).a, line(d.g).a, line(d.b).a);
    return lit(vec3f(line(all.r).r, line(all.g).g, line(all.b).b) + max(d - 1.0, ZERO), c.a);
}
