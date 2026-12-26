// Another frame (0) with each square where it lies in this one, by what `motion` found (1). row 22: the side of a square,
// 1 = only by whole texels.
fn weights(part: f32) -> vec4f {
    let a = part * part;
    let b = a * part;
    return vec4f(-0.5 * part + a - 0.5 * b, 1.0 - 2.5 * a + 1.5 * b, 0.5 * part + 2.0 * a - 1.5 * b, -0.5 * a + 0.5 * b);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    var moved = texel_of(picture_1, at / i32(rows[22].x)).xy;
    if rows[22].y > 0.5 {
        moved = round(moved);
    }
    let whole = floor(moved);
    let start = at + vec2i(whole);
    let part = moved - whole;
    if all(part < vec2f(1e-3)) {
        return vec4f(texel_of(picture_0, start).xyz, 1.0);
    }
    let across = weights(part.x);
    let down = weights(part.y);
    var sum = vec3f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            sum += texel_of(picture_0, start + vec2i(x - 1, y - 1)).xyz * across[x] * down[y];
        }
    }
    return vec4f(sum, 1.0);
}
