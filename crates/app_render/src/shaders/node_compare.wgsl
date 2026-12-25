// Is it so? row 2: operation (the place in schema::COMPARE).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let n = numbers_at(in.uv);
    let far = abs(n.x - n.y);
    let is_same = same(n.x, n.y);
    var is_so = false;
    switch u32(rows[2].x) {
        case 0u: { is_so = n.x < n.y && !is_same; }
        case 1u: { is_so = n.x <= n.y || is_same; }
        case 2u: { is_so = n.x > n.y && !is_same; }
        case 3u: { is_so = n.x >= n.y || is_same; }
        case 4u: { is_so = far <= n.z; }
        default: { is_so = far > n.z; }
    }
    return vec4f(vec3f(select(0.0, 1.0, is_so)), 1.0) * alpha_at(in.uv);
}
