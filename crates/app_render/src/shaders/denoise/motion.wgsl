// Where each square of this frame (0) lies in another one (1), in texels: first in a small picture, then finer from what
// was found there (2). row 22: the side of a square, that of the squares in 2, how far to look, 1 = there is something in
// 2. row 23 x: 1 = also between two texels.
fn cost(corner: vec2i, moved: vec2i) -> f32 {
    let side = i32(rows[22].x);
    var sum = 0.0;
    for (var y = 0; y < side; y++) {
        for (var x = 0; x < side; x++) {
            let at = corner + vec2i(x, y);
            sum += abs(texel_of(picture_0, at).x - texel_of(picture_1, at + moved).x);
        }
    }
    return sum / f32(side * side);
}

// How far beside the middle one the least of three lies.
fn between(before: f32, here: f32, after: f32) -> f32 {
    let bend = before * before - 2.0 * here * here + after * after;
    if bend <= 1e-12 {
        return 0.0;
    }
    return clamp(0.5 * (before * before - after * after) / bend, -0.5, 0.5);
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let square = vec2i(in.texel.xy);
    let side = i32(rows[22].x);
    let corner = square * side;
    var best = vec2i(0);
    // Flat places look the same everywhere: to stand still, and to go with what is around, count a little more.
    var least = cost(corner, best) * 0.95;
    if rows[22].w > 0.5 {
        let there = (vec2f(corner) + f32(side) * 0.5) * 0.5 / rows[22].y;
        let own = vec2i(there);
        let next = own + select(vec2i(-1), vec2i(1), fract(there) >= vec2f(0.5));
        let tries = array<vec2i, 3>(own, vec2i(next.x, own.y), vec2i(own.x, next.y));
        for (var i = 0; i < 3; i++) {
            let moved = vec2i(round(texel_of(picture_2, tries[i]).xy * 2.0));
            let price = cost(corner, moved) * select(0.97, 0.95, i == 0);
            if price < least {
                least = price;
                best = moved;
            }
        }
    }
    let start = best;
    let far = i32(rows[22].z);
    for (var y = -far; y <= far; y++) {
        for (var x = -far; x <= far; x++) {
            let moved = start + vec2i(x, y);
            let price = cost(corner, moved);
            if price < least {
                least = price;
                best = moved;
            }
        }
    }
    var exact = vec2f(best);
    if rows[23].x > 0.5 {
        let here = cost(corner, best);
        exact.x += between(cost(corner, best - vec2i(1, 0)), here, cost(corner, best + vec2i(1, 0)));
        exact.y += between(cost(corner, best - vec2i(0, 1)), here, cost(corner, best + vec2i(0, 1)));
    }
    return vec4f(exact, 0.0, 1.0);
}
