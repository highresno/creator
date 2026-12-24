// Outlines, brush dabs and soft edges: first how much of each texel they cover, then their ink.
//
// Coverage goes into a sheet with a place of its own for every mark. An outline adds, for each of its lines, the signed
// area between the line and the bottom of its place; around a closed outline that sums up to the exact share of the texel
// that is inside, times the winding. So edges have as many steps as there are, at any size and angle.

struct Mark {
    // In texels of the target: left, top, width, height.
    place: vec4f,
    // Where its coverage lies in the sheet, sheet texels for each texel of the target, has coverage at all.
    sheet: vec4f,
    // From the target to the ink's pixels, two rows. .w: kind of ink, opacity.
    ink_x: vec4f,
    ink_y: vec4f,
    // The colour (light, premultiplied), or the two ends of a gradient.
    color: vec4f,
    // Radius, first stop, number of stops, is cut by `clip`.
    more: vec4f,
    // Left, top, right, bottom in pixels of the layer, and from the target to there.
    clip: vec4f,
    clip_x: vec4f,
    clip_y: vec4f,
    // Where the coverage lies in the sheet: left, top, right, bottom. All of it, blur included.
    bounds: vec4f,
    // Sigma of the blur in sheet texels.
    blur: vec4f,
}

@group(0) @binding(0) var<uniform> size: vec4f; // of the target of this pass
@group(0) @binding(1) var<storage, read> pieces: array<vec4f>;
@group(0) @binding(2) var<storage, read> marks: array<Mark>;
@group(0) @binding(3) var<storage, read> stops: array<vec4f>;
@group(0) @binding(4) var sheet: texture_2d<f32>;

fn on_target(at: vec2f) -> vec4f {
    return vec4f(at / size.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
}

fn corner(i: u32) -> vec2f {
    return vec2f(f32(i & 1u), f32(i >> 1u));
}

// ---------- lines of outlines, added up ----------

struct Line {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) ends: vec4f,
}

// pieces: the ends of the line, then its place in the sheet (left, top, right, bottom).
@vertex
fn line_corner(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Line {
    let ends = pieces[i * 2u];
    let place = pieces[i * 2u + 1u];
    let low = clamp(floor(min(ends.xy, ends.zw)), place.xy, place.zw);
    let high = clamp(ceil(max(ends.xy, ends.zw)), place.xy, place.zw);
    let at = mix(low, vec2f(high.x, place.w), corner(v));
    return Line(on_target(at), ends);
}

// The integral of clamp(h, 0, 1).
fn summed(h: f32) -> f32 {
    let c = clamp(h, 0.0, 1.0);
    return 0.5 * c * c + max(h - 1.0, 0.0);
}

@fragment
fn line_cover(in: Line) -> @location(0) vec4f {
    let texel = floor(in.at.xy);
    let a = in.ends.xy;
    let b = in.ends.zw;
    let low = max(min(a.x, b.x), texel.x);
    let high = min(max(a.x, b.x), texel.x + 1.0);
    let wide = high - low;
    if wide <= 0.0 {
        return vec4f(0.0);
    }
    // How far the line is above the bottom of the texel, at both sides.
    let slope = (b.y - a.y) / (b.x - a.x);
    let start = texel.y + 1.0 - (a.y + (low - a.x) * slope);
    let to = texel.y + 1.0 - (a.y + (high - a.x) * slope);
    var part = 1.0;
    if max(start, to) <= 0.0 {
        part = 0.0;
    } else if min(start, to) < 1.0 {
        let rise = to - start;
        part = select((summed(to) - summed(start)) / rise, clamp((start + to) * 0.5, 0.0, 1.0), abs(rise) < 1e-3);
    }
    return vec4f(part * wide * sign(b.x - a.x));
}

// ---------- brush dabs, each laid over the last ----------

struct Dab {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) dab: vec4f,
    @location(1) @interpolate(flat) place: vec4f,
    @location(2) @interpolate(flat) flow: f32,
}

// pieces: middle, where it begins to fade, where it has faded; its place; flow.
@vertex
fn dab_corner(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Dab {
    let dab = pieces[i * 3u];
    let place = pieces[i * 3u + 1u];
    let at = clamp(dab.xy + (corner(v) * 2.0 - 1.0) * (dab.w + 1.0), place.xy, place.zw);
    return Dab(on_target(at), dab, place, pieces[i * 3u + 2u].x);
}

@fragment
fn dab_cover(in: Dab) -> @location(0) vec4f {
    let fade = clamp((distance(in.at.xy, in.dab.xy) - in.dab.z) / (in.dab.w - in.dab.z), 0.0, 1.0);
    return vec4f((0.5 + 0.5 * cos(3.14159265 * fade)) * in.flow);
}

// ---------- the soft edge of a mask: the strongest counts ----------

struct Soft {
    @builtin(position) at: vec4f,
    @location(0) faded: f32,
    @location(1) @interpolate(flat) place: vec4f,
}

// pieces: a corner and how far it has faded; its place.
@vertex
fn soft_corner(@builtin(vertex_index) v: u32) -> Soft {
    let piece = pieces[v * 2u];
    return Soft(on_target(piece.xy), piece.z, pieces[v * 2u + 1u]);
}

@fragment
fn soft_cover(in: Soft) -> @location(0) vec4f {
    if any(in.at.xy < in.place.xy) || any(in.at.xy > in.place.zw) {
        discard;
    }
    let left = 1.0 - clamp(in.faded, 0.0, 1.0);
    return vec4f(left * left * (3.0 - 2.0 * left));
}

// ---------- blurring a part of the sheet ----------

struct Part {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) mark: u32,
}

@vertex
fn part_corner(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Part {
    let bounds = marks[i].bounds;
    return Part(on_target(mix(bounds.xy, bounds.zw, corner(v))), i);
}

fn covered(at: vec2i) -> f32 {
    return min(abs(textureLoad(sheet, at, 0).r), 1.0);
}

fn blurred(in: Part, step: vec2i) -> vec4f {
    let bounds = marks[in.mark].bounds;
    let sigma = marks[in.mark].blur.x;
    let reach = i32(ceil(sigma * 3.0));
    let texel = vec2i(in.at.xy);
    var sum = 0.0;
    var weights = 0.0;
    for (var i = -reach; i <= reach; i++) {
        let at = texel + step * i;
        let weight = exp(-0.5 * f32(i * i) / (sigma * sigma));
        weights += weight;
        if all(vec2f(at) >= bounds.xy) && all(vec2f(at) < bounds.zw) {
            sum += covered(at) * weight;
        }
    }
    return vec4f(sum / weights);
}

@fragment
fn blur_across(in: Part) -> @location(0) vec4f {
    return blurred(in, vec2i(1, 0));
}

@fragment
fn blur_down(in: Part) -> @location(0) vec4f {
    return blurred(in, vec2i(0, 1));
}

// ---------- ink ----------

@vertex
fn ink_corner(@builtin(vertex_index) v: u32, @builtin(instance_index) i: u32) -> Part {
    let place = marks[i].place;
    return Part(on_target(place.xy + place.zw * corner(v)), i);
}

fn coverage(mark: Mark, texel: vec2f) -> f32 {
    if mark.sheet.w < 0.5 {
        return 1.0;
    }
    let at = mark.sheet.xy + (texel - mark.place.xy) * mark.sheet.z;
    if mark.sheet.z == 1.0 {
        return covered(vec2i(at));
    }
    // Blurred ones are kept smaller: smooth between their texels.
    let low = floor(at - 0.5);
    let part = at - 0.5 - low;
    let first = vec2i(mark.bounds.xy);
    let last = vec2i(mark.bounds.zw) - 1;
    let a = clamp(vec2i(low), first, last);
    let b = clamp(vec2i(low) + 1, first, last);
    let top = mix(covered(a), covered(vec2i(b.x, a.y)), part.x);
    return mix(top, mix(covered(vec2i(a.x, b.y)), covered(b), part.x), part.y);
}

fn light_part(v: vec3f) -> vec3f {
    let c = max(v, vec3f(0.0));
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

// Between two stops the colours are mixed as they are shown, as every program does.
fn graded(mark: Mark, along: f32) -> vec4f {
    let first = u32(mark.more.y);
    let count = u32(mark.more.z);
    var color = stops[first * 2u + 1u];
    for (var i = 1u; i < count; i++) {
        let before = stops[(first + i - 1u) * 2u].x;
        let here = stops[(first + i) * 2u].x;
        if along >= here {
            color = stops[(first + i) * 2u + 1u];
        } else if along > before {
            color = mix(color, stops[(first + i) * 2u + 1u], (along - before) / (here - before));
            break;
        } else {
            break;
        }
    }
    return vec4f(light_part(color.rgb) * color.a, color.a);
}

@fragment
fn ink(in: Part) -> @location(0) vec4f {
    let mark = marks[in.mark];
    let texel = in.at.xy;
    var cover = coverage(mark, texel) * mark.ink_y.w;
    if mark.more.w > 0.5 {
        let at = vec2f(dot(mark.clip_x.xyz, vec3f(texel, 1.0)), dot(mark.clip_y.xyz, vec3f(texel, 1.0)));
        // Texels for each pixel of the layer, to keep the cut edge smooth.
        let step = max(vec2f(length(mark.clip_x.xy), length(mark.clip_y.xy)), vec2f(1e-9));
        let inside = min(at - mark.clip.xy, mark.clip.zw - at) / step;
        cover *= clamp(min(inside.x, inside.y) + 0.5, 0.0, 1.0);
    }
    if mark.ink_x.w < 0.5 {
        return mark.color * cover;
    }
    let at = vec2f(dot(mark.ink_x.xyz, vec3f(texel, 1.0)), dot(mark.ink_y.xyz, vec3f(texel, 1.0)));
    let start = mark.color.xy;
    var along = distance(at, start) / max(mark.more.x, 1e-6);
    if mark.ink_x.w < 1.5 {
        let way = mark.color.zw - start;
        along = dot(at - start, way) / max(dot(way, way), 1e-12);
    }
    return graded(mark, along) * cover;
}
