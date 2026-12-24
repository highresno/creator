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

// The base of AgX as Blender has it, fitted by B. Wrensch.
fn agx(light: vec3f) -> vec3f {
    let inset = mat3x3f(
        0.842479062253094, 0.0423282422610123, 0.0423756549057051,
        0.0784335999999992, 0.878468636469772, 0.0784336,
        0.0792237451477643, 0.0791661274605434, 0.879142973793104,
    );
    let outset = mat3x3f(
        1.19687900512017, -0.0528968517574562, -0.0529716355144438,
        -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
        -0.0990297440797205, -0.0989611768448433, 1.15107367264116,
    );
    let stops = log2(max(inset * max(light, vec3f(0.0)), vec3f(1e-10)));
    let c = (clamp(stops, vec3f(-12.47393), vec3f(4.026069)) + 12.47393) / 16.5;
    let a = c * c;
    let b = a * a;
    let bent = 15.5 * b * a - 40.14 * b * c + 31.96 * b - 6.868 * a * c + 0.4298 * a + 0.1191 * c - 0.00232;
    return clamp(outset * bent, vec3f(0.0), vec3f(1.0));
}

// Light as the screen shows it in a view: 0 standard, 1 AgX, 2 and 3 all of HDR (PQ to 1000 nits, HLG) dimmed to fit.
fn viewed(view: f32, light: vec3f) -> vec3f {
    switch u32(view) {
        case 1u: { return agx(light); }
        case 2u: { return to_display(light / 4.926108); }
        case 3u: { return to_display(light / 3.774118); }
        default: { return to_display(light); }
    }
}
