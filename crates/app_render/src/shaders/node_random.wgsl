// The same as graph::chance. Numbers: lowest, highest, id, seed. row 2: the frame it is new on.
fn mixed(hash: u32, number: f32) -> u32 {
    let out = (hash ^ bitcast<u32>(number + 0.0)) * 1540483477u;
    return out ^ (out >> 15u);
}

// A picture holds a number a hair too high or too low. One that is as good as whole is whole.
fn steady(number: f32, from_picture: f32) -> f32 {
    return select(number, round(number), from_picture > 0.5 && abs(number - round(number)) < 0.002 * max(abs(number), 1.0));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let n = numbers_at(in.uv);
    var hash = mixed(mixed(mixed(2166136261u, steady(n.z, rows[1].z)), steady(n.w, rows[1].w)), rows[2].x);
    hash *= 1540483477u;
    hash = (hash ^ (hash >> 13u)) * 3266489917u;
    hash ^= hash >> 16u;
    let share = f32(hash & 0xffffffu) / 16777215.0;
    return lit(vec3f(n.x + (n.y - n.x) * share), alpha_at(in.uv));
}
