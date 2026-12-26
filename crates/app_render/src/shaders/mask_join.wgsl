// One more shape in a mask. picture_0: the mask so far, picture_1: the shape. row 0: how (0 add, 1 subtract, 2 intersect,
// 3 exclude), how strong the shape is, count its brightness instead of its alpha, it is a painting: colours count.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let a = read(picture_0, in.uv).a;
    let shape = read(picture_1, in.uv);
    if rows[0].w > 0.5 {
        return painted(read(picture_0, in.uv), shape * rows[0].y);
    }
    var b = shape.a;
    if rows[0].z > 0.5 {
        // Brightness as he sees it, black where nothing is.
        b = to_display(vec3f(light_of(shape.rgb))).r;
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

// `on` lies above `under` where both are seen.
fn painted(under: vec4f, on: vec4f) -> vec4f {
    switch u32(rows[0].x) {
        case 1u: { return under * (1.0 - on.a); }
        case 2u: { return under * on.a; }
        case 3u: { return under * (1.0 - on.a) + on * (1.0 - under.a); }
        default: { return on + under * (1.0 - on.a); }
    }
}
