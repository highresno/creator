// How much of a picture is there, from a number or from another picture (picture_1). row 2: from its alpha instead of its
// brightness, turned around, keep the picture's own alpha as well.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let map = read(picture_1, in.uv);
    var share = rows[0].x;
    if rows[1].x > 0.5 {
        share = select(number_of(map) * map.a, map.a, rows[2].x > 0.5);
    }
    share = clamp(share, 0.0, 1.0);
    share = select(share, 1.0 - share, rows[2].y > 0.5);
    share *= select(1.0, c.a, rows[2].z > 0.5);
    return vec4f(without_alpha(c), 1.0) * share;
}
