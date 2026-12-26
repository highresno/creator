// row 0: the centre in pixels of the texture, what the texture covers. 1 and 2: `vignette`. 3: colour.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    // On the numbers of the screen, as Grade does it.
    let light = vignette(in.uv * rows[0].zw - rows[0].xy, rows[1], rows[2].xy);
    // The colour comes where light is taken away.
    let gone = max(1.0 - light, 0.0) * rows[3].a;
    return lit(seen(c) * light + rows[3].rgb * gone, c.a);
}
