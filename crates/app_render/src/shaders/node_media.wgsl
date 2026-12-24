// A file laid on the layer. row 0: where it starts and how much it covers, in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let uv = (in.uv - rows[0].xy) / rows[0].zw;
    let inside = min(uv, 1.0 - uv) / max(fwidth(uv), vec2f(1e-6));
    return read(picture_0, uv) * clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
}
