// A flat picture that lies in the target, also in perspective. rows 0-2: from a texel to a pixel of the picture's layer.
// 3: the layer's area (left, top, right, bottom). 4: the picture's origin and how much it covers.

// How much of a texel lies between two lines that are one unit apart: `line` is above 0 inside.
fn line_cover(line: vec3f, texel: vec2f) -> f32 {
    return dot(line, vec3f(texel, 1.0)) / max(abs(line.x) + abs(line.y), 1e-12) + 0.5;
}

// How much of this texel is inside the area: its edges stay smooth however it is turned. Nothing behind who looks, and
// nothing that is too close (`app_geom::NEAREST`).
fn plane_cover(texel: vec2f) -> f32 {
    let away = dot(rows[2].xyz, vec3f(texel, 1.0));
    if away <= 0.0 || away > 50.0 {
        return 0.0;
    }
    let left = line_cover(rows[0].xyz - rows[3].x * rows[2].xyz, texel);
    let top = line_cover(rows[1].xyz - rows[3].y * rows[2].xyz, texel);
    let right = line_cover(rows[3].z * rows[2].xyz - rows[0].xyz, texel);
    let bottom = line_cover(rows[3].w * rows[2].xyz - rows[1].xyz, texel);
    return clamp(min(min(left, right), min(top, bottom)), 0.0, 1.0);
}

// The picture at a texel. In perspective a part of it may be much smaller than it was drawn, so many of its texels are
// put together there.
fn plane_read(picture: texture_2d<f32>, texel: vec2f) -> vec4f {
    let spot = vec3f(texel, 1.0);
    let away = dot(rows[2].xyz, spot);
    let at = vec2f(dot(rows[0].xyz, spot), dot(rows[1].xyz, spot)) / away;
    let uv = (at - rows[4].xy) / rows[4].zw;
    if all(rows[2].xy == vec2f(0.0)) {
        return read(picture, uv);
    }
    let across = (vec2f(rows[0].x, rows[1].x) - at * rows[2].x) / away / rows[4].zw;
    let down = (vec2f(rows[0].y, rows[1].y) - at * rows[2].y) / away / rows[4].zw;
    let size = vec2f(textureDimensions(picture));
    let taps = vec2i(clamp(ceil(vec2f(length(across * size), length(down * size)) - 0.25), vec2f(1.0), vec2f(8.0)));
    var sum = vec4f(0.0);
    for (var y = 0; y < taps.y; y++) {
        for (var x = 0; x < taps.x; x++) {
            let part = (vec2f(f32(x), f32(y)) + 0.5) / vec2f(taps) - 0.5;
            sum += read(picture, uv + across * part.x + down * part.y);
        }
    }
    return sum / f32(taps.x * taps.y);
}
