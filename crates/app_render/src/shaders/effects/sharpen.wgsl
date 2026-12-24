// The picture, and the same blurred. row 0: strength, threshold. 1, 2: as in read_edge.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let blurred = read(picture_1, in.uv);
    if blurred.a <= 0.0 {
        return c;
    }
    var more = seen(c) - seen(blurred);
    more *= smoothstep(vec3f(rows[0].y * 0.5), vec3f(rows[0].y * 1.5 + 1e-5), abs(more));
    return lit(seen(c) + more * rows[0].x, c.a);
}
