// rows 0-2: the layer in uv, sizes and turn (spot). 3: scale, randomness, evolution, seed. 4: what it gives.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if !is_inside(in.uv, rows[0]) {
        return vec4f(0.0);
    }
    let p = spot(in.uv, rows[0], rows[1], rows[2]) / min(rows[1].z, rows[1].w) * rows[3].x;
    let cell = floor(p);
    let seed = rows[3].w;
    var nearest = 9.0;
    var second = 9.0;
    var home = cell;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let step = vec2f(f32(x), f32(y));
            let h = random3(vec3f(cell + step, seed));
            let turn = 6.2831853 * (rows[3].z * (0.5 + h.z) + h.xy);
            let far = length(step + 0.5 + 0.5 * sin(turn) * rows[3].y - (p - cell));
            if far < nearest {
                second = nearest;
                nearest = far;
                home = cell + step;
            } else {
                second = min(second, far);
            }
        }
    }
    switch u32(rows[4].x) {
        case 1u: {
            return lit(random3(vec3f(home, seed + 71.0)), 1.0);
        }
        case 2u: {
            return lit(vec3f(clamp((second - nearest) * 4.0, 0.0, 1.0)), 1.0);
        }
        default: {
            return lit(vec3f(nearest), 1.0);
        }
    }
}
