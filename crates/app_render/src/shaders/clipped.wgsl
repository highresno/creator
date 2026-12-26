// What has become altogether black as blue, what has become white as red, to see what is lost.
// row 0: 1 = show what is black, 1 = show what is white.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = open_display(without_alpha(c));
    if c.a <= 0.0 {
        return c;
    }
    if rows[0].y > 0.5 && max(d.r, max(d.g, d.b)) >= 0.999 {
        return vec4f(open_light(vec3f(1.0, 0.2, 0.2)), 1.0) * vec4f(vec3f(c.a), c.a);
    }
    if rows[0].x > 0.5 && min(d.r, min(d.g, d.b)) <= 0.001 {
        return vec4f(open_light(vec3f(0.2, 0.4, 1.0)), 1.0) * vec4f(vec3f(c.a), c.a);
    }
    return c;
}
