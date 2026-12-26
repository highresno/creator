// Where a colour lies between those inside and those outside. Pictures: inside, its squares, outside, its squares. The answer
// is the numbers that give that place from a colour, or (row 0) how well the two can be told apart.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let inside = read(picture_0, in.uv).rgb;
    let outside = read(picture_2, in.uv).rgb;
    let far = length(inside - outside) + 1e-5;
    let way = (inside - outside) / far;
    let vary = vec2f(
        dot(max(read(picture_1, in.uv).rgb - inside * inside, vec3f(0.0)), way * way),
        dot(max(read(picture_3, in.uv).rgb - outside * outside, vec3f(0.0)), way * way),
    );
    let wide = sqrt(vary);
    if rows[0].x > 0.5 {
        // Without anything known on one side there is nothing to tell apart.
        let known = read(picture_0, in.uv).a * read(picture_2, in.uv).a;
        return vec4f(clamp((far / (wide.x + wide.y + 0.03) - 0.8) / 1.6, 0.0, 1.0) * known);
    }
    // What differs no more than the background itself is background.
    let low = 0.3 * wide.y;
    let high = max(far - 0.18 * wide.x, low + 0.35 * far);
    return vec4f(way, -(dot(outside, way) + low)) / max(high - low, 1e-3);
}
