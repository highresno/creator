// Adds up a square of 64 x 64 texels. Runs with only light.wgsl in front.
struct Square {
    // Display values times alpha, and alpha.
    sum: vec4f,
    // The lowest and the highest number, and how many texels counted.
    range: vec4f,
}

@group(0) @binding(0) var<uniform> area: vec4f;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> squares: array<Square>;

@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = textureDimensions(picture);
    var sum = vec4f(0.0);
    var low = 3.4e38;
    var high = -3.4e38;
    var count = 0.0;
    for (var y = id.y * 64u; y < min(size.y, (id.y + 1u) * 64u); y++) {
        for (var x = id.x * 64u; x < min(size.x, (id.x + 1u) * 64u); x++) {
            let at = vec2f(f32(x), f32(y)) + 0.5;
            if any(at < area.xy) || any(at > area.zw) {
                continue;
            }
            let c = textureLoad(picture, vec2u(x, y), 0);
            let shown = open_display(select(vec3f(0.0), c.rgb / max(c.a, 1e-6), c.a > 0.0));
            let number = light_of(shown);
            // What the card could not hold does not count.
            if !(abs(number) < 1e30) {
                continue;
            }
            sum += vec4f(shown * c.a, c.a);
            low = min(low, number);
            high = max(high, number);
            count += 1.0;
        }
    }
    let across = (size.x + 63u) / 64u;
    squares[id.y * across + id.x] = Square(sum, vec4f(low, high, count, 0.0));
}
