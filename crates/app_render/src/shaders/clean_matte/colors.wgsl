// One round of finding the colours in front and behind that together give what is seen, each like its neighbours. After
// T. Germer and others, Fast Multi-Level Foreground Estimation. Pictures: the layer, the matte, in front, behind.
// row 0: the one behind is wanted.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let a = read(picture_1, in.uv).a;
    let texel = 1.0 / vec2f(textureDimensions(picture_1));
    var front = vec3f(0.0);
    var behind = vec3f(0.0);
    var weights = 0.0;
    for (var i = 0; i < 4; i++) {
        let way = select(vec2f(0.0, f32(i * 2 - 5)), vec2f(f32(i * 2 - 1), 0.0), i < 2);
        let at = in.uv + way * texel;
        let weight = 0.005 + 0.1 * abs(a - read(picture_1, at).a);
        front += weight * read(picture_2, at).rgb;
        behind += weight * read(picture_3, at).rgb;
        weights += weight;
    }
    let b = 1.0 - a;
    // Where the layer has no colour of its own, only the neighbours count.
    let known = clamp(c.a, 0.0, 1.0);
    let color = without_alpha(c) * known;
    let m = vec3f(a * a * known + weights, a * b * known, b * b * known + weights);
    let whole = m.x * m.z - m.y * m.y;
    let wanted = mat2x3f(a * color + front, b * color + behind);
    let is = select(m.z * wanted[0] - m.y * wanted[1], m.x * wanted[1] - m.y * wanted[0], rows[0].x > 0.5) / whole;
    return vec4f(clamp(is, vec3f(0.0), vec3f(max(1.0, max(color.r, max(color.g, color.b))))), 1.0);
}
