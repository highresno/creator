// Softened, and with row 22 x = 2 only every second texel each way.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let at = vec2i(in.texel.xy) * i32(rows[22].x);
    let weights = array<f32, 3>(0.375, 0.25, 0.0625);
    var sum = vec4f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            sum += texel_of(picture_0, at + vec2i(x, y)) * weights[abs(x)] * weights[abs(y)];
        }
    }
    return sum;
}
