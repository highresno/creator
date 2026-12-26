// The lamp is not a point, so its reflections are not sharp. row 0: how far to read each way, in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var sum = vec4f(0.0);
    var all = 0.0;
    for (var n = -12; n <= 12; n++) {
        let far = f32(n) / 12.0;
        let much = exp(-3.0 * far * far);
        // Many edges on top of each other may be more than the picture can hold.
        sum += min(read(picture_0, in.uv + rows[0].xy * far), vec4f(60000.0)) * much;
        all += much;
    }
    return sum / all;
}
