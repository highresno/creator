// rows 0-2: the layer in uv, sizes and turn (spot). 3: type, size in pixels. picture_0: the colours, display values.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if !is_inside(in.uv, rows[0]) {
        return vec4f(0.0);
    }
    let q = spot(in.uv, rows[0], rows[1], rows[2]);
    var at = q.x / rows[3].y + 0.5;
    if rows[3].x > 1.5 {
        at = fract(atan2(q.y, q.x) / 6.28318531);
    } else if rows[3].x > 0.5 {
        at = length(q) / rows[3].y * 2.0;
    }
    let last = f32(textureDimensions(picture_0).x) - 1.0;
    let place = clamp(at, 0.0, 1.0) * last;
    var ink = textureLoad(picture_0, vec2i(i32(place + 0.5), 0), 0);
    if rows[3].z > 0.5 {
        let next = textureLoad(picture_0, vec2i(min(i32(place) + 1, i32(last)), 0), 0);
        ink = mix(textureLoad(picture_0, vec2i(i32(place), 0), 0), next, fract(place));
    }
    return lit(ink.rgb, ink.a);
}
