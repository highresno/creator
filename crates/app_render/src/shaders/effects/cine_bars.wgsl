// rows 0-2: from pixels of the layer to pixels of the comp. 3: where the texture begins and what it covers. 4: what the bars
// leave free, in the comp. 5: as far as they go there. 6: colour.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let p = vec3f(rows[3].xy + in.uv * rows[3].zw, 1.0);
    let q = vec3f(dot(rows[0].xyz, p), dot(rows[1].xyz, p), dot(rows[2].xyz, p));
    let at = q.xy / q.z;
    // How far into a bar, in pixels of the comp.
    let far = max(max(rows[4].x - at.x, at.x - rows[4].z), max(rows[4].y - at.y, at.y - rows[4].w));
    var cover = clamp(0.5 + far / max(fwidth(far), 1e-6), 0.0, 1.0) * rows[6].a;
    if q.z <= 0.0 || !is_inside(at, rows[5]) {
        cover = 0.0;
    }
    return read(picture_0, in.uv) * (1.0 - cover) + lit(rows[6].rgb, cover);
}
