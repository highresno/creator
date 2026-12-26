// The matte (0) at rest: of what it and the frames around it say (1, 2), the average of the half in the middle. row 0: how
// much of that, 1 = there is something in 2.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let own = read(picture_0, in.uv).a;
    let near = read(picture_1, in.uv);
    let far = read(picture_2, in.uv) * rows[0].y;
    var all = array<vec2f, 5>(vec2f(own, 1.0), near.xy, near.zw, far.xy, far.zw);
    for (var i = 1; i < 5; i++) {
        for (var n = i; n > 0 && all[n].x < all[n - 1].x; n--) {
            let one = all[n];
            all[n] = all[n - 1];
            all[n - 1] = one;
        }
    }
    var whole = 0.0;
    for (var i = 0; i < 5; i++) {
        whole += all[i].y;
    }
    var before = 0.0;
    var sum = 0.0;
    for (var i = 0; i < 5; i++) {
        let after = before + all[i].y;
        sum += all[i].x * max(min(after, whole * 0.75) - max(before, whole * 0.25), 0.0);
        before = after;
    }
    return vec4f(mix(own, sum / (whole * 0.5), rows[0].x));
}
