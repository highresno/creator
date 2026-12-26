// The matte (0) without what did not grow back (1). A part of what is there is taken, so its edge goes with it.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let m = read(picture_0, in.uv).a;
    let texel = 1.0 / vec2f(textureDimensions(picture_1));
    var most = vec2f(0.0);
    var least = vec2f(1.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = read(picture_1, in.uv + vec2f(f32(x), f32(y)) * texel);
            most = max(most, c.rb);
            least = min(least, c.gb);
        }
    }
    let stays = select(1.0, clamp(most.x / max(most.y, 1e-4), 0.0, 1.0), most.y > 1e-3);
    let open = select(1.0, clamp((1.0 - least.x) / max(1.0 - least.y, 1e-4), 0.0, 1.0), least.y < 0.999);
    let less = m * stays;
    return vec4f(1.0 - (1.0 - less) * open);
}
