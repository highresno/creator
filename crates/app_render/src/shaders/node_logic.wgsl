// On and off. row 2: the answers for (off, off), (off, on), (on, off) and (on, on).
@fragment
fn main(in: At) -> @location(0) vec4f {
    let n = numbers_at(in.uv);
    let at = select(0u, 2u, n.x > 0.5) + select(0u, 1u, n.y > 0.5);
    return vec4f(vec3f(rows[2][at]), 1.0) * alpha_at(in.uv);
}
