// An adjustment layer: what is below (picture_1), changed (picture_0), inside the layer's shape. Rows as in
// layer.wgsl.
// row 6: cut at the layer's edge, and limited by picture_2 (its alpha) as well.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var cover = rows[5].x;
    if rows[6].x > 0.5 {
        cover *= plane_cover(in.texel.xy);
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
