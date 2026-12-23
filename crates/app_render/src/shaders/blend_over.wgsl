// Both premultiplied. Where only one of them is, it is shown as it is.
fn blend_over(mode: u32, below: vec4f, above: vec4f) -> vec4f {
    let mixed = blend_colors(mode, without_alpha(below), without_alpha(above));
    let color = below.rgb * (1.0 - above.a) + mixed * above.a * below.a + above.rgb * (1.0 - below.a);
    return vec4f(color, below.a + above.a * (1.0 - below.a));
}
