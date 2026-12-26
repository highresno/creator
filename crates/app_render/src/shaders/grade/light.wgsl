// White balance and exposure, which are about light, and haze. picture_1: how much haze there is, as a line over the
// brightness. row 0: what each colour is multiplied with, how much haze goes. row 1: the haze.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let whole = read(picture_0, in.uv);
    var c = without_alpha(whole);
    let dehaze = rows[0].a;
    if dehaze != 0.0 {
        let haze = rows[1].rgb;
        let line = read(picture_1, in.uv).rg;
        let d = open_display(c);
        let left = clamp(1.0 - 0.95 * clamp(line.x * light_of(d) + line.y, 0.0, 1.0), 0.1, 1.0);
        let clear = max((d - haze) / left + haze, d * 0.15);
        let more = d + (haze - d) * -dehaze * 0.5 * (1.0 - left * 0.5);
        c = open_light(max(select(more, mix(d, clear, dehaze), dehaze > 0.0), ZERO));
    }
    return vec4f(c * rows[0].rgb, 1.0) * vec4f(vec3f(whole.a), whole.a);
}
