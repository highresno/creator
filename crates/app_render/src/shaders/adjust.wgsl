// An adjustment layer: what is below (picture_1), changed (picture_0), inside the layer's shape. Rows as in layer.wgsl.
// row 6: cut at the layer's edge, and limited by picture_2 (its alpha) as well.
fn layer_point(texel: vec2f) -> vec2f {
    let at = vec3f(texel, 1.0);
    let w = dot(rows[2].xyz, at);
    return vec2f(dot(rows[0].xyz, at), dot(rows[1].xyz, at)) / w;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = layer_point(in.texel.xy);
    let step = max(fwidth(at), vec2f(1e-6));
    let inside = min(at - rows[3].xy, rows[3].zw - at) / step;
    var cover = rows[5].x;
    if rows[6].x > 0.5 {
        cover *= clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
    }
    if rows[6].y > 0.5 {
        cover *= textureLoad(picture_2, vec2i(in.texel.xy), 0).a;
    }
    let below = textureLoad(picture_1, vec2i(in.texel.xy), 0);
    var changed = read(picture_0, in.uv);
    if u32(rows[5].y) > 0u {
        changed = blend_over(u32(rows[5].y), below, changed);
    }
    return mix(below, changed, cover);
}
