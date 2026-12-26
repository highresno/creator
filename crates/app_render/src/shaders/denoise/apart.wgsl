// The numbers of the film as how bright and what colour. The film has no use for its alpha here.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = textureLoad(picture_0, vec2i(in.texel.xy), 0).rgb;
    let y = light_of(c);
    return vec4f(y, (c.b - y) / 1.8556, (c.r - y) / 1.5748, 1.0);
}
