// A layer laid into its comp. rows 0-4: as in plane_parts.wgsl. 5: opacity, blend mode, has a picture, has something
// below. 6: the colour when there is no picture. 7 and on: lines it is cut along by others in space, with the side that
// is kept (1 = on the line or above, -1 = below, 0 = no more lines).
fn is_cut_away(texel: vec2f) -> bool {
    for (var i = 7; i < 32; i++) {
        let side = rows[i].w;
        if side == 0.0 {
            break;
        }
        if (dot(rows[i].xyz, vec3f(texel, 1.0)) >= 0.0) != (side > 0.0) {
            return true;
        }
    }
    return false;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    var cover = plane_cover(in.texel.xy);
    if is_cut_away(in.texel.xy) {
        cover = 0.0;
    }
    var above = rows[6];
    if rows[5].z > 0.5 && cover > 0.0 {
        above = plane_read(picture_0, in.texel.xy);
    }
    above *= cover * rows[5].x;
    if rows[5].w < 0.5 {
        return above;
    }
    let below = textureLoad(picture_1, vec2i(in.texel.xy), 0);
    return blend_over(u32(rows[5].y), below, above);
}
