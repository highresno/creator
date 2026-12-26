// The detail of one size, each texel averaged with those around it that look the same. 0 = `guide`, 1 = what is clean
// already in the next smaller picture, 2 = the next smaller picture as it was. row 22: which size, how much of the
// brightness and of the colour is cleaned. a = how much of the noise is left.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy);
    let here = textureLoad(picture_0, at, 0);
    let share = rows[LEVELS + i32(rows[22].x)].xyz;
    // What the other frames have taken away already is not there any more.
    let noise = max(noise_at(from_half(picture_2, at).x) * share / max(here.a, 1.0), vec3f(1e-10));
    let much = max(rows[22].yz, vec2f(1e-3));

    var patches: array<vec3f, 9>;
    for (var i = 0; i < 9; i++) {
        patches[i] = texel_of(picture_0, at + vec2i(i % 3 - 1, i / 3 - 1)).xyz;
    }
    var sum = vec3f(0.0);
    var weights = vec3f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            var apart = vec3f(0.0);
            var there = vec3f(0.0);
            for (var i = 0; i < 9; i++) {
                let other = texel_of(picture_0, at + vec2i(x + i % 3 - 1, y + i / 3 - 1)).xyz;
                let d = other - patches[i];
                apart += d * d;
                if i == 4 {
                    there = other;
                }
            }
            apart /= 18.0 * noise;
            let color = (apart.y + apart.z) * 0.5;
            let bright_weight = exp(-max(max(apart.x, 0.7 * color) - 1.0, 0.0) * 1.5 / (much.x * much.x));
            let color_weight = exp(-max(max(0.6 * apart.x, color) - 1.0, 0.0) * 0.5 / (much.y * much.y));
            let weight = vec3f(bright_weight, color_weight, color_weight);
            let detail = there - from_half(picture_1, at + vec2i(x, y)).xyz;
            sum += weight * detail;
            weights += weight;
        }
    }
    return vec4f(sum / weights, 1.0 / weights.x);
}
