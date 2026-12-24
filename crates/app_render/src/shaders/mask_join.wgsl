// One more shape in a mask. picture_0: the mask so far, picture_1: the shape. row 0: how (0 add, 1 subtract, 2 intersect,
// 3 exclude), how strong the shape is, count its brightness instead of its alpha.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let a = read(picture_0, in.uv).a;
    let shape = read(picture_1, in.uv);
    var b = shape.a;
    if rows[0].z > 0.5 {
        // Brightness as he sees it, black where nothing is.
        b = to_display(vec3f(dot(shape.rgb, vec3f(0.2126, 0.7152, 0.0722)))).r;
    }
    b = clamp(b, 0.0, 1.0) * rows[0].y;
    var out = a + b - a * b;
    switch u32(rows[0].x) {
        case 1u: { out = a * (1.0 - b); }
        case 2u: { out = a * b; }
        case 3u: { out = a + b - 2.0 * a * b; }
        default: {}
    }
    return vec4f(out);
}
