// rows 0-2: the layer in uv, sizes and turn (spot). 3: width, height, round corners, feather. 4: type, sides, depth of a
// star, texels for each pixel. 5: colour.
// depth 0 = a polygon, 1 = the inner corners meet in the middle.
fn star(at: vec2f, sides: f32, depth: f32) -> f32 {
    let half_side = 3.14159265 / sides;
    let turned = atan2(at.x, -at.y);
    let along = turned - 2.0 * half_side * floor(turned / (2.0 * half_side)) - half_side;
    let corner = vec2f(cos(half_side), sin(half_side));
    let edge = normalize(vec2f(corner.x * depth, corner.y));
    var p = length(at) * vec2f(cos(along), abs(sin(along))) - corner;
    p += edge * clamp(-dot(p, edge), 0.0, corner.y / edge.y);
    return length(p) * sign(p.x);
}

// How far outside the edge, in pixels. Below 0 = inside.
fn outside(p: vec2f) -> f32 {
    let b = max(rows[3].xy * 0.5, vec2f(0.01));
    let low = min(b.x, b.y);
    let kind = u32(rows[4].x);
    if kind == 0u {
        let round = min(rows[3].z, low);
        let q = abs(p) - b + round;
        return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - round;
    }
    let q = p / b;
    if kind == 1u {
        let l = length(q);
        return select(l * (l - 1.0) / max(length(q / b), 1e-6), -low, l < 1e-4);
    }
    return star(q, rows[4].y, select(rows[4].z, 0.0, kind == 2u)) * low;
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let far = outside(spot(in.uv, rows[0], rows[1], rows[2]));
    var cover = clamp(0.5 - far / max(fwidth(far), 1e-6), 0.0, 1.0);
    if rows[3].w > 0.0 {
        cover = 1.0 - smoothstep(-0.5, 0.5, far / rows[3].w);
    }
    if !is_inside(in.uv, rows[0]) {
        return vec4f(0.0);
    }
    return lit(rows[5].rgb, cover * rows[5].a);
}
