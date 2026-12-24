// row 0: how many steps.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = seen(c);
    let n = rows[0].x;
    return lit(min(floor(d * n), max(vec3f(n - 1.0), floor(d) * n)) / (n - 1.0), c.a);
}
