// The layer (0) with the matte (1), and at its edge the colours without the background (2). row 0: how much of these, show the
// matte itself.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let a = read(picture_1, in.uv).a;
    if rows[0].y > 0.5 {
        return vec4f(open_light(vec3f(a)), 1.0);
    }
    let front = read(picture_2, in.uv).rgb;
    let own = mix(without_alpha(c), front, rows[0].x * clamp((1.0 - a) * 50.0, 0.0, 1.0));
    return vec4f(mix(front, own, smoothstep(0.0, 0.05, c.a)) * a, a);
}
