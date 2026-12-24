// Adds up a square of 64 x 64 texels. Runs on its own, without common.wgsl.
struct Square {
    // Display values times alpha, and alpha.
    sum: vec4f,
    // The lowest and the highest number, and how many texels counted.
    range: vec4f,
}

@group(0) @binding(0) var<uniform> area: vec4f;
@group(0) @binding(1) var picture: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> squares: array<Square>;

fn open_display(c: vec3f) -> vec3f {
    let low = c * 12.92;
    let middle = 1.055 * pow(max(c, vec3f(0.0)), vec3f(1.0 / 2.4)) - 0.055;
    let high = 1.0 + (c - 1.0) / 2.275;
    return select(select(middle, low, c <= vec3f(0.0031308)), high, c > vec3f(1.0));
}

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
            let number = dot(shown, vec3f(0.2126, 0.7152, 0.0722));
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
