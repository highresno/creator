// Highlights and shadows. Where they begin and end is fixed, in stops from middle grey, and never measured in the picture:
// so a film does not flicker. picture_1: the line of the guided filter. row 0: highlights, shadows.
const GREY = 2.474;

@fragment
fn main(in: At) -> @location(0) vec4f {
    let whole = read(picture_0, in.uv);
    let c = without_alpha(whole);
    let line = read(picture_1, in.uv);
    let base = (line.r * stops(c) + line.g) / max(line.a, 1e-5) + GREY;
    let high = rows[0].x;
    let low = rows[0].y;
    let up = 0.62 * smoothstep(-1.6, 1.4, base) * (1.0 - smoothstep(1.2, 3.0, base) * 0.8);
    let down = 1.25 * smoothstep(-1.6, 2.6, base) + 0.5 * max(base - 2.2, 0.0);
    let dark = smoothstep(-11.0, -6.0, base) * (1.0 - smoothstep(-4.2, 1.2, base));
    let by = high * select(up, down, high < 0.0) + low * select(0.95, 1.0, low > 0.0) * dark;
    return vec4f(c * exp2(by) * whole.a, whole.a);
}
