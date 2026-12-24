// row 0: from min, from max, to min, to max. 1: how it goes between them, steps, clamp.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let to = rows[0].zw;
    var wide = rows[0].y - rows[0].x;
    if abs(wide) < 1e-5 {
        wide = 1e-5;
    }
    var f = (seen(c) - rows[0].x) / wide;
    switch u32(rows[1].x) {
        case 1u: {
            f = floor(f * (rows[1].y + 1.0)) / max(rows[1].y, 1.0);
        }
        case 2u: {
            f = clamp(f, ZERO, ONE);
            f = f * f * (3.0 - 2.0 * f);
        }
        case 3u: {
            f = clamp(f, ZERO, ONE);
            f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        }
        default: {}
    }
    var out = to.x + f * (to.y - to.x);
    if rows[1].z > 0.5 {
        out = clamp(out, vec3f(min(to.x, to.y)), vec3f(max(to.x, to.y)));
    }
    return lit(out, c.a);
}
