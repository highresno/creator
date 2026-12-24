// An effect at two levels of a number, mixed by a picture of numbers (picture_2). rows 0 and 1: see number_in_map.
// row 2: the two levels, what 1 in the picture is, and whether the levels are squares.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var number = number_in_map(picture_2, in.uv, rows[0], rows[1]) * rows[2].z;
    if rows[2].w > 0.5 {
        number = max(number, 0.0);
        number *= number;
    }
    let share = clamp((number - rows[2].x) / (rows[2].y - rows[2].x), 0.0, 1.0);
    return mix(read(picture_0, in.uv), read(picture_1, in.uv), share);
}
