// The Math node on red, green and blue. row 2: operation (the place in schema::MATH), clamp.
fn math(op: u32, a: f32, b: f32) -> f32 {
    switch op {
        case 0u: { return a + b; }
        case 1u: { return a - b; }
        case 2u: { return a * b; }
        case 3u: { return select(0.0, a / b, b != 0.0); }
        case 4u: { return power(a, b); }
        case 5u: { return select(0.0, log(a) / log(b), a > 0.0 && b > 0.0 && b != 1.0); }
        case 6u: { return sqrt(max(a, 0.0)); }
        case 7u: { return abs(a); }
        case 8u: { return exp(min(a, 80.0)); }
        case 9u: { return min(a, b); }
        case 10u: { return max(a, b); }
        case 11u: { return select(0.0, 1.0, a < b && !same(a, b)); }
        case 12u: { return select(0.0, 1.0, a > b && !same(a, b)); }
        case 13u: { return sign(a); }
        case 14u: { return floor(a + 0.5); }
        case 15u: { return floor(steady(a)); }
        case 16u: { return ceil(steady(a)); }
        case 17u: { return max(a - floor(steady(a)), 0.0); }
        case 18u: { return select(0.0, a - b * trunc(steady(a / b)), b != 0.0); }
        case 19u: { return select(a, floor(steady(a / b)) * b, b != 0.0); }
        case 20u: { return sin(a); }
        case 21u: { return cos(a); }
        default: { return tan(a); }
    }
}

// Below 0 only whole powers have an answer.
fn power(a: f32, b: f32) -> f32 {
    if a > 0.0 {
        return pow(a, b);
    }
    if a == 0.0 {
        return select(0.0, 1.0, b == 0.0);
    }
    let size = pow(-a, b);
    let half = b * 0.5;
    return select(0.0, select(-size, size, half == floor(half)), b == floor(b));
}

@fragment
fn main(in: At) -> @location(0) vec4f {
    let first = read(picture_0, in.uv);
    let second = read(picture_1, in.uv);
    let a = select(vec3f(rows[0].x), seen(first), rows[1].x > 0.5);
    let b = select(vec3f(rows[0].y), seen(second), rows[1].y > 0.5);
    let op = u32(rows[2].x);
    var out = vec3f(math(op, a.r, b.r), math(op, a.g, b.g), math(op, a.b, b.b));
    if rows[2].y > 0.5 {
        out = clamp(out, vec3f(0.0), vec3f(1.0));
    }
    return lit(out, select(second.a, first.a, rows[1].x > 0.5));
}
