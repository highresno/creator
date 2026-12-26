// The clean numbers (0) as light, as `film.wgsl` makes it of the film itself (1), whose alpha it keeps. rows 0-2: to the
// primaries of Rec.709; in row 0 the curve, in row 1 soft highlights, in row 2 the
// top value of a colour. row 3: how many texels go into one, across and down;
// how much of the brightness and of the colour is cleaned.
fn light(at: vec2i) -> vec4f {
    let place = clamp(at, vec2i(0), vec2i(textureDimensions(picture_0)) - 1);
    let film = textureLoad(picture_1, place, 0);
    let bright = light_of(film.rgb);
    let was = vec3f(bright, (film.b - bright) / 1.8556, (film.r - bright) / 1.5748);
    let c = mix(was, textureLoad(picture_0, place, 0).xyz, min(rows[3].zww, vec3f(1.0)));
    let r = c.x + 1.5748 * c.z;
    let b = c.x + 1.8556 * c.y;
    let g = (c.x - light_of(vec3f(r, 0.0, b))) / light_of(vec3f(0.0, 1.0, 0.0));
    let to_rec709 = array<vec3f, 3>(rows[0].xyz, rows[1].xyz, rows[2].xyz);
    let numbers = clamp(vec3f(r, g, b), vec3f(0.0), vec3f(rows[2].w));
    return vec4f(film_light(numbers, rows[0].w, to_rec709, rows[1].w > 0.5) * film.a, film.a);
}

// Between four, or right on one.
fn between(at: vec2f) -> vec4f {
    let low = floor(at - 0.5 + 1e-3);
    let part = at - 0.5 - low;
    let corner = vec2i(low);
    if all(abs(part) < vec2f(2e-3)) {
        return light(corner);
    }
    let above = mix(light(corner), light(corner + vec2i(1, 0)), part.x);
    let below = mix(light(corner + vec2i(0, 1)), light(corner + vec2i(1, 1)), part.x);
    return mix(above, below, part.y);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let step = rows[3].xy;
    let count = vec2i(max(ceil(step - 1e-3), vec2f(1.0)));
    let corner = floor(in.texel.xy) * step;
    var sum = vec4f(0.0);
    for (var y = 0; y < count.y; y++) {
        for (var x = 0; x < count.x; x++) {
            sum += between(corner + (vec2f(f32(x), f32(y)) + 0.5) / vec2f(count) * step);
        }
    }
    return sum / f32(count.x * count.y);
}
