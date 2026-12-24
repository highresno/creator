// Only what is bright enough to glow. row 0: threshold, softness.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let soft = rows[0].y + 1e-4;
    return c * smoothstep(rows[0].x - soft, rows[0].x + soft, light_of(seen(c)));
}
