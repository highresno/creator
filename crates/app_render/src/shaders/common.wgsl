// In front of every shader. A pass has rows of four numbers and up to four pictures.
@group(0) @binding(0) var<uniform> rows: array<vec4f, 16>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var picture_0: texture_2d<f32>;
@group(0) @binding(3) var picture_1: texture_2d<f32>;
@group(0) @binding(4) var picture_2: texture_2d<f32>;
@group(0) @binding(5) var picture_3: texture_2d<f32>;

struct At {
    @builtin(position) texel: vec4f,
    @location(0) uv: vec2f,
}

// One triangle over the whole picture.
@vertex
fn whole(@builtin(vertex_index) i: u32) -> At {
    let corner = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return At(vec4f(corner * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), corner);
}

fn read(picture: texture_2d<f32>, uv: vec2f) -> vec4f {
    return textureSampleLevel(picture, smooth_sampler, uv, 0.0);
}

fn without_alpha(c: vec4f) -> vec3f {
    return select(vec3f(0.0), c.rgb / max(c.a, 1e-6), c.a > 0.0);
}

fn to_display(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

fn to_light(c: vec3f) -> vec3f {
    let v = max(c, vec3f(0.0));
    return select(pow((v + 0.055) / 1.055, vec3f(2.4)), v / 12.92, v <= vec3f(0.04045));
}
