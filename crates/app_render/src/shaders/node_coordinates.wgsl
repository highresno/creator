// Where a pixel is. row 0: unit (0 to 1 across the layer; -1 to 1 with 0 in the middle and 1 at the nearest edge;
// pixels from the middle), which one, and how large the layer is.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let size = rows[0].zw;
    let p = (in.uv - 0.5) * size;
    var at = p;
    var far = length(p);
    if rows[0].x < 0.5 {
        at = in.uv;
        far = length(p / size) / 0.70710678;
    } else if rows[0].x < 1.5 {
        at = p / (min(size.x, size.y) * 0.5);
        far = length(at);
    }
    switch u32(rows[0].y) {
        case 0u: { return lit(vec3f(at, 0.0), 1.0); }
        case 1u: { return lit(vec3f(at.x), 1.0); }
        case 2u: { return lit(vec3f(at.y), 1.0); }
        case 3u: { return lit(vec3f(far), 1.0); }
        default: { return lit(vec3f(fract(atan2(p.y, p.x) / 6.28318531)), 1.0); }
    }
}
