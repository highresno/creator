// row 0: left, top, right, bottom in pixels of the texture. 1: what the texture covers, feather, texels for each pixel.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let p = in.uv * rows[1].xy;
    let far = vec4f(p - rows[0].xy, rows[0].zw - p);
    var kept = clamp(far * rows[1].w + 0.5, vec4f(0.0), vec4f(1.0));
    if rows[1].z > 0.0 {
        kept = smoothstep(vec4f(-0.5), vec4f(0.5), far / rows[1].z);
    }
    return read(picture_0, in.uv) * kept.x * kept.y * kept.z * kept.w;
}
