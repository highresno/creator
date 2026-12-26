// All the light of a flare. picture_0 to picture_2: the reflections, picture_3: how much of the lamp is seen.
// row 0: the film at the left top corner, and how far it goes across and down, in millimetres. 1: the lamp, its radius, squeeze.
// 2: its light, how much haze. 3: how much star, how much dust, half the opening, blades.
// 4: how round, turn, the area of the opening. 5 to 10: how long each point of the star is, and how much it is turned.
fn number(n: u32) -> f32 {
    return rows[5u + n / 4u][n % 4u];
}

// Specks and wiped streaks on the front glass, lit by the lamp.
fn specks(mm: vec2f) -> f32 {
    let place = mm / 20.25 * 16.0;
    var sum = 0.0;
    for (var n = 0u; n < 9u; n++) {
        let one = floor(place) + vec2f(f32(n % 3u), f32(n / 3u)) - 1.0;
        let random = random3(vec3f(one, 1.0));
        let other = random3(vec3f(one, 2.0));
        let large = random.z * random.z * random.z;
        let radius = 0.019 + 0.4 * large * large * random.z;
        let much = (0.03 + 0.3 * other.x * other.x * other.x) * min(1.0, 0.11 / radius);
        sum += much * (1.0 - smoothstep(radius * 0.72, radius, length(place - one - random.xy)));
    }
    let along = vec2f(mm.x * 0.8 + mm.y * 0.6, mm.y * 0.8 - mm.x * 0.6) * vec2f(0.07, 0.35);
    let base = floor(along);
    let part = smoothstep(vec2f(0.0), vec2f(1.0), along - base);
    let above = mix(random3(vec3f(base, 3.0)).x, random3(vec3f(base, 3.0) + vec3f(1.0, 0.0, 0.0)).x, part.x);
    let below = mix(random3(vec3f(base, 3.0) + vec3f(0.0, 1.0, 0.0)).x, random3(vec3f(base, 3.0) + vec3f(1.0, 1.0, 0.0)).x, part.x);
    return sum + 0.2 * max(0.0, mix(above, below, part.y) - 0.45);
}

// Light bent around each blade. The smaller the opening, the longer it gets.
fn star(d: vec2f, radius: f32) -> vec3f {
    let blades = u32(rows[3].w);
    let one = 6.2831853 / f32(blades);
    let blade = rows[3].z * 2.0 * sin(one * 0.5);
    let wave = vec3f(0.61, 0.545, 0.46) * 0.05;
    var sum = vec3f(0.0);
    for (var n = 0u; n < blades; n++) {
        let a = (f32(n) + 0.5) * one - rows[4].y + (number(n + 12u) - 0.5) * 0.025;
        let way = vec2f(cos(a), sin(a));
        let along = abs(dot(d, way));
        let off = dot(d, vec2f(-way.y, way.x));
        let opens = along * (0.010 + rows[4].x * one * 0.42);
        let wide = sqrt(radius * radius * 1.2 + wave * wave / (blade * blade) * 0.6 + opens * opens);
        let bright = blade * wave / (39.5 * (along * along + radius * radius));
        sum += bright * exp(-off * off / (wide * wide)) / (wide * 1.77) * (0.45 + 1.1 * number(n));
    }
    return sum;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let seen = read(picture_3, vec2f(0.5)).r;
    if seen <= 0.0 {
        return vec4f(0.0);
    }
    let mm = rows[0].xy + in.uv * rows[0].zw;
    var light = (read(picture_0, in.uv) + read(picture_1, in.uv) + read(picture_2, in.uv)).rgb;
    let d = (mm - rows[1].xy) / vec2f(rows[1].w, 1.0);
    let far = dot(d, d);
    let lamp = rows[2].rgb;
    // Spread by the glass, the barrel and dust: a glow near the lamp, and a thin veil everywhere that lifts black.
    let haze = rows[2].w;
    if haze > 0.0 {
        let glow = lamp * haze * (0.0011 / (far + 0.05) / (1.0 + far * 0.12) + 0.00017 / (far + 6.0) + 0.0000014);
        let strongest = max(lamp.r, max(lamp.g, lamp.b));
        light += glow * mix(vec3f(1.0), lamp / max(strongest, 1e-6), 0.35);
        if rows[3].y > 0.0 {
            light += glow * rows[3].y * specks(mm) * 7.0;
        }
    }
    if rows[3].x > 0.0 {
        light += lamp * rows[3].x * 1.6 / rows[4].z * star(d, rows[1].z);
    }
    light *= seen;
    // What is very bright goes towards white and fills up slowly, as on film, but it never ends.
    let most = max(light.r, max(light.g, light.b));
    light = mix(light, vec3f(most), smoothstep(1.0, 9.0, most) * 0.75);
    return vec4f((1.0 - exp(-1.15 * light)) * (1.0 + 0.15 * log(1.0 + light / 4.0)), 0.0);
}
