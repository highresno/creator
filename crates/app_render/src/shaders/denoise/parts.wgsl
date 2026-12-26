// What the passes of Denoise share. They work on the numbers of the film as the camera wrote them, apart in how bright
// (x) and two of colour (y, z).
// rows 0-15: how much noise there is (its square), from black to a little over white. rows 16-19: how much of it there is
// in each size of detail, the finest first. row 20: how much is left of it in the average of seven by seven pixels, 1 =
// as if no pixel knew of the next. rows 22 and on: of the pass itself.
const BINS: i32 = 16;
const BIN_TOP: f32 = 1.1;
const LEVELS: i32 = 16;
const BROAD: i32 = 20;

fn noise_at(bright: f32) -> vec3f {
    let at = clamp(bright / BIN_TOP, 0.0, 1.0) * f32(BINS - 1);
    let low = min(i32(at), BINS - 2);
    return mix(rows[low].xyz, rows[low + 1].xyz, at - f32(low));
}

fn texel_of(picture: texture_2d<f32>, at: vec2i) -> vec4f {
    return textureLoad(picture, clamp(at, vec2i(0), vec2i(textureDimensions(picture)) - 1), 0);
}

// From half the size: texel n of it stands on texel 2n.
fn from_half(picture: texture_2d<f32>, at: vec2i) -> vec4f {
    return read(picture, (vec2f(at) * 0.5 + 0.5) / vec2f(textureDimensions(picture)));
}
