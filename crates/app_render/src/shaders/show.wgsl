// The finished picture for the screen: display values, still premultiplied. row 0: the comp's view, 1 when it is known what
// it will lie on. row 1: that colour, in display values.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    if rows[0].y > 0.5 {
        // Mixed in light, as a film is. The window lays it over without light, so what that adds is taken off first.
        let through = 1.0 - c.a;
        let light = to_light(viewed(rows[0].x, c.rgb)) + to_light(rows[1].rgb) * through;
        return vec4f(max(to_display(light) - rows[1].rgb * through, vec3f(0.0)), c.a);
    }
    return vec4f(viewed(rows[0].x, without_alpha(c)) * c.a, c.a);
}
