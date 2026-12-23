// A layer laid into its comp. rows 0-2: from a texel of the comp to a pixel of the layer. 3: the layer's area
// (left, top, right, bottom). 4: the picture's origin and how much it covers. 5: opacity, blend mode, has a picture,
// has something below. 6: the colour when there is no picture.
fn layer_point(texel: vec2f) -> vec2f {
    let at = vec3f(texel, 1.0);
    let w = dot(rows[2].xyz, at);
    return vec2f(dot(rows[0].xyz, at), dot(rows[1].xyz, at)) / w;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = layer_point(in.texel.xy);
    // How much of this texel is inside: edges stay smooth however the layer is turned.
    let step = max(fwidth(at), vec2f(1e-6));
    let inside = min(at - rows[3].xy, rows[3].zw - at) / step;
    let cover = clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
    var above = rows[6];
    if rows[5].z > 0.5 {
        above = read(picture_0, (at - rows[4].xy) / rows[4].zw);
    }
    above *= cover * rows[5].x;
    if rows[5].w < 0.5 {
        return above;
    }
    let below = textureLoad(picture_1, vec2i(in.texel.xy), 0);
    return blend_over(u32(rows[5].y), below, above);
}
