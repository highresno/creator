// How much of the lamp is seen, as one texel. picture_0: what lies in front of it, with the lamp as large as it goes.
// picture_1: the film itself. row 0: the lamp in the film (middle, and how far out, in uv). row 1: is the film looked at,
// and how bright it is there when the lamp is not hidden at all.
@fragment
fn main() -> @location(0) vec4f {
    var hidden = 0.0;
    var bright = 0.0;
    for (var n = 0; n < 64; n++) {
        let far = sqrt((f32(n) + 0.5) / 64.0);
        let turn = f32(n) * 2.39996323;
        let way = vec2f(cos(turn), sin(turn)) * far;
        hidden += read(picture_0, vec2f(0.5) + way * 0.5).a;
        let at = rows[0].xy + way * rows[0].zw;
        // Outside the picture nobody knows, so there it is seen.
        let is_beside = any(at < vec2f(0.0)) || any(at > vec2f(1.0));
        bright += select(light_of(to_display(read(picture_1, at).rgb)), 1.0, is_beside);
    }
    let by_film = smoothstep(rows[1].y * 0.6, rows[1].y, bright / 64.0);
    let much = clamp(1.0 - hidden / 64.0, 0.0, 1.0) * mix(1.0, by_film, rows[1].x);
    return vec4f(much);
}
