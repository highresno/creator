// The reflections in a lens: a net of rays goes in through the front glass, is thrown back twice, and lands on the film.
// Where the net is pressed together it is bright. `app_lens` follows the same rays on the processor.
//
// lens: 0 way of the light, how many surfaces. 1 the film, the iris, coating: how much, and for which colour.
// 2 squeeze, light, the least a net can be pressed, rings at the edge. 3 blades, how round, turn, dust.
// 4 colour of the lamp, half the front glass. 5 from the film to the picture: x and y at 0, and for each millimetre.
// 6 how many reflections have the fine net, pieces across in the fine and in the coarse.
// 7 to 15 what a colour adds to red, green and blue, and its wavelength. Then two rows for each surface:
// place, curve, half its width, is it round; index (two numbers), tint of the coating, is it the iris.
// reflections: five rows each. Both surfaces, how much it is there, how much of its own colour is taken away.
// Where its rays go in. Its middle, how much it is widened. How far from there it may go. What it is multiplied by.
@group(0) @binding(0) var<storage, read> lens: array<vec4f>;
@group(0) @binding(1) var<storage, read> reflections: array<vec4f>;

const WAVES = 9u;
const SURFACES = 16u;
const LOST = 50.0;

struct Corner {
    @builtin(position) place: vec4f,
    // Where it went through the iris, up to three times.
    @location(0) iris: vec4f,
    @location(1) last: vec2f,
    // How far out on the glass, how much the net is pressed together, and above 0 when it never came through.
    @location(2) glass: vec3f,
    @location(3) front: vec2f,
    @location(4) @interpolate(flat) light: vec3f,
}

struct Ray {
    at: vec2f,
    // Not a list: DirectX can not write to a place in one that is only known while a loop runs.
    iris: vec4f,
    last: vec2f,
    glass: f32,
    light: f32,
}

// A layer between two others: how much is thrown back of light that comes at this angle, both ways it can swing.
fn thrown_by_layer(before: f32, layer: f32, after: f32, c0: f32, made_for: f32, wave: f32) -> f32 {
    let s = before * sqrt(max(0.0, 1.0 - c0 * c0));
    let c1 = sqrt(max(0.0, 1.0 - (s / layer) * (s / layer)));
    let c2 = sqrt(max(1e-4, 1.0 - (s / after) * (s / after)));
    let a = (before * c0 - layer * c1) / (before * c0 + layer * c1);
    let b = (layer * c1 - after * c2) / (layer * c1 + after * c2);
    let p = (layer * c0 - before * c1) / (layer * c0 + before * c1);
    let q = (after * c1 - layer * c2) / (after * c1 + layer * c2);
    let d = 2.0 * cos(3.14159265 * made_for / wave * c1);
    let across = (a * a + b * b + a * b * d) / (1.0 + a * a * b * b + a * b * d);
    let along = (p * p + q * q + p * q * d) / (1.0 + p * p * q * q + p * q * d);
    return 0.5 * (across + along);
}

fn thrown_back(before: f32, after: f32, angle: f32, wave: f32, tint: f32) -> f32 {
    if min(before, after) > 1.2 {
        let glued = (before - after) / (before + after);
        return glued * glued;
    }
    let coating = lens[1].z;
    let made_for = lens[1].w * tint;
    let one = thrown_by_layer(before, 1.38, after, angle, made_for, wave);
    if coating < 0.5 {
        return mix(thrown_by_layer(before, before, after, angle, made_for, wave), one, coating * 2.0);
    }
    let many = thrown_by_layer(before, sqrt(before * after), after, angle, made_for, wave) * 0.6 + 0.0008;
    return mix(one, many, coating * 2.0 - 1.0);
}

fn index_after(surface: i32, wave: f32) -> f32 {
    if surface < 0 {
        return 1.0;
    }
    let glass = lens[SURFACES + u32(surface) * 2u + 1u];
    return glass.x + glass.y / (wave * wave);
}

fn follow(start: vec2f, wave: f32, front: i32, behind: i32) -> Ray {
    var ray = Ray(vec2f(0.0), vec4f(0.0), vec2f(0.0), 0.0, 1.0);
    var p = vec3f(start, 0.0);
    var d = lens[0].xyz;
    let count = i32(lens[0].w);
    var at = 0;
    var step = 1;
    var thrown = 0;
    var by_iris = 0u;
    for (var n = 0; n < 3 * count + 6; n++) {
        if at >= count {
            p += d * ((lens[1].x - p.z) / d.z);
            if thrown == 0 && behind == count {
                thrown = 1;
                d.z = -d.z;
                step = -1;
                at = count - 1;
                ray.light *= 0.05;
                continue;
            }
            ray.at = p.xy;
            return ray;
        }
        if at < 0 {
            break;
        }
        let surface = lens[SURFACES + u32(at) * 2u];
        let glass = lens[SURFACES + u32(at) * 2u + 1u];
        p += d * ((surface.x - p.z) / d.z);
        if glass.w > 0.5 {
            let place = p.xy / lens[1].y;
            if by_iris == 0u {
                ray.iris = vec4f(place, ray.iris.zw);
            } else if by_iris == 1u {
                ray.iris = vec4f(ray.iris.xy, place);
            } else {
                ray.last = place;
            }
            by_iris += 1u;
            at += step;
            continue;
        }
        let c = surface.y;
        let e = surface.w;
        let a = d.x * d.x + e * d.y * d.y + d.z * d.z;
        let b = p.x * d.x + e * p.y * d.y;
        let q = p.x * p.x + e * p.y * p.y;
        let g = d.z - c * b;
        let hit = g * g - c * c * a * q;
        if hit < 0.0 {
            break;
        }
        p += d * (c * q / (g + sign(d.z) * sqrt(hit)));
        ray.glass = max(ray.glass, length(p.xy) / surface.z);
        if ray.glass > 2.0 {
            break;
        }
        var out = vec3f(-c * p.x, -c * e * p.y, 1.0 - c * (p.z - surface.x));
        var along = dot(out, d);
        let before = index_after(at - 1, wave);
        let after = index_after(at, wave);
        if (thrown == 0 && at == behind) || (thrown == 1 && at == front) {
            let side = select(vec2f(after, before), vec2f(before, after), step > 0);
            ray.light *= thrown_back(side.x, side.y, abs(along), wave, glass.z);
            d -= 2.0 * along * out;
            thrown += 1;
            step = -step;
            at += step;
            continue;
        }
        let bend = select(after / before, before / after, step > 0);
        if along < 0.0 {
            out = -out;
            along = -along;
        }
        let left = 1.0 - bend * bend * (1.0 - along * along);
        if left < 0.0 {
            break;
        }
        d = bend * d + (sqrt(left) - bend * along) * out;
        at += step;
    }
    ray.glass = LOST;
    return ray;
}

fn came_through(ray: Ray) -> bool {
    return ray.glass < 40.0 && abs(ray.at.x) < 1e3 && abs(ray.at.y) < 1e3;
}

@vertex
fn corner(@builtin(vertex_index) knot: u32, @builtin(instance_index) which: u32) -> Corner {
    let number = which / WAVES;
    let color = lens[7u + which % WAVES];
    let many = u32(select(lens[6].z, lens[6].y, f32(number) < lens[6].x));
    let grid = vec2f(f32(knot % (many + 1u)), f32(knot / (many + 1u))) / f32(many);
    let what = reflections[number * 5u];
    let goes_in = reflections[number * 5u + 1u];
    let middle = reflections[number * 5u + 2u];
    let reach = reflections[number * 5u + 3u].xy;
    let tint = reflections[number * 5u + 4u].rgb;

    // Two more rays close to it say how the net is pressed together here.
    let start = mix(goes_in.xy, goes_in.zw, grid);
    let beside = max(0.004, 0.003 * max(goes_in.z - goes_in.x, goes_in.w - goes_in.y));
    let ray = follow(start, color.w, i32(what.x), i32(what.y));
    let across = follow(start + vec2f(beside, 0.0), color.w, i32(what.x), i32(what.y));
    let up = follow(start + vec2f(0.0, beside), color.w, i32(what.x), i32(what.y));
    let x = (across.at - ray.at) / beside;
    let y = (up.at - ray.at) / beside;
    let pressed = x.x * y.y - x.y * y.x;
    let is_there = came_through(ray) && came_through(across) && came_through(up) && abs(pressed) < 1e6 && ray.light < 1.0;

    var made: Corner;
    var at = vec2f(0.0);
    made.glass = vec3f(LOST, LOST, 1.0);
    made.front = start;
    if is_there {
        let own = color.rgb * lens[4].rgb * tint;
        let given = dot(color.rgb, vec3f(1.0 / 3.0)) * dot(lens[4].rgb, vec3f(1.0 / 3.0)) * tint;
        made.light = mix(own, given, what.w) * ray.light * lens[2].y * what.z;
        made.iris = ray.iris;
        made.last = ray.last;
        made.glass = vec3f(ray.glass, pressed * middle.z * middle.w, 0.0);
        at = ray.at;
    }
    var off = (at - middle.xy) * middle.zw;
    if abs(off.x) > reach.x || abs(off.y) > reach.y {
        off = clamp(off, -reach, reach);
        made.glass.x = 9.0;
    }
    let place = (middle.xy + off) * vec2f(lens[2].x, 1.0);
    made.place = vec4f(lens[5].xy + place * lens[5].zw, 0.0, 1.0);
    return made;
}

// How far out in the iris, 1 = at the edge of a blade.
fn in_iris(p: vec2f) -> f32 {
    let one = 6.2831853 / lens[3].x;
    let turned = atan2(p.y, p.x) + lens[3].z;
    let a = turned - one * floor(turned / one) - one * 0.5;
    return length(p) * mix(cos(a) / cos(one * 0.5), 1.0, lens[3].y);
}

fn scattered(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}

// Specks on the front glass stand in the way, and are seen inside the large reflections.
fn past_dust(front: vec2f) -> f32 {
    let place = front / lens[4].w * 9.0;
    let cell = floor(place);
    var left = 1.0;
    for (var n = 0u; n < 4u; n++) {
        let one = cell + vec2f(f32(n & 1u), f32(n >> 1u));
        let middle = one + vec2f(scattered(one), scattered(one + 7.3)) * 0.9 - 0.4;
        let size = scattered(one + 3.1) * scattered(one + 3.1);
        let radius = 0.02 + 0.09 * size * size;
        let is_there = step(0.45, scattered(one + 1.7));
        left *= 1.0 - 0.8 * is_there * (1.0 - smoothstep(radius * 0.6, radius * 1.5, length(place - middle)));
    }
    return left;
}

@fragment
fn land(in: Corner) -> @location(0) vec4f {
    let out = max(in_iris(in.iris.xy), max(in_iris(in.iris.zw), in_iris(in.last)));
    let soft = fwidth(out) + 0.012;
    // One corner of this piece never came through the glass.
    if in.glass.z > 0.0 {
        discard;
    }
    let inside = 1.0 - smoothstep(1.0 - soft, 1.0 + soft * 0.5, out);
    var much = inside * (1.0 - smoothstep(0.97, 1.02, in.glass.x));
    if much <= 0.0 {
        discard;
    }
    // Light bends around the edge of the iris: thin rings along it.
    let edge = max(0.0, 1.0 - out);
    much *= 1.0 + lens[2].w * exp(-edge * 7.0) * (0.35 + 0.65 * cos(edge * 38.0));
    if lens[3].w > 0.0 {
        much *= mix(1.0, past_dust(in.front), lens[3].w);
    }
    return vec4f(min(in.light * much / (abs(in.glass.y) + lens[2].z), vec3f(400.0)), 0.0);
}
