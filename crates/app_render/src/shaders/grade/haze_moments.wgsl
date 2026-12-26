// Brightness, its square, how dark it is, and the two together. Alpha is not needed: what is empty was filled in.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    return vec4f(c.g, c.g * c.g, c.r, c.r * c.g);
}
