// What several passes of Grade need.
// How bright it is in stops.
fn stops(light: vec3f) -> f32 {
    return log2(max(light_of(light), 0.0) + 1.0 / 65536.0);
}
