// How bright it is as he sees it, which is what motion is looked for in.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = seen(read(picture_0, in.uv));
    return vec4f(light_of(c), 0.0, 0.0, 1.0);
}
