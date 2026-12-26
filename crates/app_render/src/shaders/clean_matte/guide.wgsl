// Around each texel, the plane in colours that comes nearest to the guess (1) from the layer (0): what looks the same gets
// the same, and noise in the guess goes. After K. He, Guided Image Filtering.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(picture_0));
    var mean = vec4f(0.0);
    var with_guess = vec3f(0.0);
    var straight = vec3f(0.0);
    var crossed = vec3f(0.0);
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let at = in.uv + vec2f(f32(x), f32(y)) * texel;
            let c = clamp(without_alpha(read(picture_0, at)), vec3f(0.0), vec3f(8.0));
            let p = read(picture_1, at).a;
            mean += vec4f(c, p) / 25.0;
            with_guess += c * p / 25.0;
            straight += c * c / 25.0;
            crossed += c.xyz * c.yzx / 25.0;
        }
    }
    let m = mean.rgb;
    // How the colours vary together: a symmetrical matrix, turned round by hand.
    let v = straight - m * m + 1e-3;
    let w = crossed - m.xyz * m.yzx;
    let a = vec3f(v.y * v.z - w.y * w.y, w.z * w.y - w.x * v.z, w.x * w.y - w.z * v.y);
    let whole = v.x * a.x + w.x * a.y + w.z * a.z;
    let b = vec2f(v.x * v.z - w.z * w.z, w.x * w.z - v.x * w.y);
    let c = v.x * v.y - w.x * w.x;
    let wanted = with_guess - m * mean.a;
    let plane = vec3f(dot(a, wanted), dot(vec3f(a.y, b), wanted), dot(vec3f(a.z, b.y, c), wanted)) / max(whole, 1e-12);
    return vec4f(plane, mean.a - dot(plane, m));
}
