// A mask drawn flat, as it lies in space (rows as in plane_parts.wgsl). row 5: what the mask is outside of what was drawn.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let cover = plane_cover(in.texel.xy);
    var mask = vec4f(0.0);
    if cover > 0.0 {
        mask = plane_read(picture_0, in.texel.xy);
    }
    return mix(vec4f(rows[5].x), mask, cover);
}
