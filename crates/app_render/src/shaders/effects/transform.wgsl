// rows 0, 1: from a pixel of the layer to where its picture came from. 2: where the new texture starts and what it
// covers. 3: the same for the old one. 4: texels for each pixel of the old one across and down, opacity.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let p = vec3f(rows[2].xy + in.uv * rows[2].zw, 1.0);
    let q = vec2f(dot(rows[0].xyz, p), dot(rows[1].xyz, p)) - rows[3].xy;
    let inside = clamp(min(q, rows[3].zw - q) * rows[4].xy + 0.5, vec2f(0.0), vec2f(1.0));
    return read(picture_0, q / rows[3].zw) * inside.x * inside.y * rows[4].z;
}
