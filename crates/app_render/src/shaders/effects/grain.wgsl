// Film grain. row 0: strength, size in pixels, seed, coloured. 1: what the texture covers, how much only in the
// midtones. 2: the middle of the layer in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    let d = seen(c);
    let p = (in.uv - rows[2].xy) * rows[1].xy / rows[0].y + 4096.0;
    let i = floor(p);
    let f = (p - i) * (p - i) * (3.0 - 2.0 * (p - i));
    let seed = rows[0].z;
    let above = mix(random3(vec3f(i, seed)), random3(vec3f(i + vec2f(1.0, 0.0), seed)), f.x);
    let below = mix(random3(vec3f(i + vec2f(0.0, 1.0), seed)), random3(vec3f(i + 1.0, seed)), f.x);
    var noise = mix(above, below, f.y) - 0.5;
    if rows[0].w < 0.5 {
        noise = vec3f(noise.r);
    }
    let light = clamp(light_of(d), 0.0, 1.0);
    let where_seen = mix(1.0, 4.0 * light * (1.0 - light) + 0.2, rows[1].z);
    return lit(d + noise * rows[0].x * where_seen, c.a);
}
