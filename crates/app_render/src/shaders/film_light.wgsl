// From the numbers of a film to linear light in Rec.709.
fn power10(x: f32) -> f32 {
    return exp2(x * 3.321928094887362);
}

// The same as `app_color::to_linear`; the numbers there are the makers' own. `kind` = `curve_number`.
fn film_curve(kind: f32, x: f32) -> f32 {
    switch u32(kind) {
        case 0u: { return straight(vec3f(x)).x; }
        case 2u: {
            let n = x * 1023.0;
            return select((n - 95.0) * 0.01125 / 76.2102946929, power10((n - 420.0) / 261.5) * 0.19 - 0.01, n >= 171.2102946929);
        }
        case 3u: {
            return select((x - 0.092809) / 5.367655, (power10((x - 0.385537) / 0.24719) - 0.052272) / 5.555556, x > 0.149658);
        }
        case 4u: {
            let a = 2231.8263090677;
            let b = 0.9071358749;
            let c = 0.0928641251;
            if x < 0.0 {
                let s = 7.0 * 0.6931471806 * exp2(7.0 - 14.0 * c / b) / (a * b);
                return x * s + (exp2(6.0 - 14.0 * c / b) - 64.0) / a;
            }
            return (exp2(14.0 * (x - c) / b + 6.0) - 64.0) / a;
        }
        case 5u: { return select((power10(x / 0.224282) - 1.0) / 155.975327 - 0.01, x / 15.1927 - 0.01, x < 0.0); }
        case 6u: {
            return select(exp((x - 0.5300133392) / 0.0869287607) - 0.0054940724, (x - 0.0924657534) / 8.2836059324, x < 0.1338837831);
        }
        case 7u: {
            if x < 0.097465473 {
                return -0.9 * (power10((0.12783901 - x) / 0.36726845) - 1.0) / 14.98325;
            }
            return 0.9 * select((power10((x - 0.12240537) / 0.36726845) - 1.0) / 14.98325, (x - 0.12512219) / 1.9754798, x <= 0.15277891);
        }
        case 8u: { return select(power10((x - 0.598206) / 0.241514) - 0.00873, (x - 0.125) / 5.6, x < 0.181); }
        case 9u: { return select((power10(3.89616 * x - 2.27752) - 0.0108) / 0.9892, (x - 0.0929) / 6.025, x <= 0.14); }
        case 10u: {
            let v = pow(max(x, 0.0), 32.0 / 2523.0);
            return pow(max(v - 0.8359375, 0.0) / (18.8515625 - 18.6875 * v), 16384.0 / 2610.0) * 49.2610837438;
        }
        case 11u: {
            return select((exp((x - 0.55991073) / 0.17883277) + 0.28466892) / 12.0, x * x / 3.0, x <= 0.5) / 0.26496256;
        }
        case 12u: { return pow(max(x, 0.0), 2.19921875); }
        case 13u: { return pow(max(x, 0.0), 1.8); }
        // A distance in metres: 0.3 is black and 300 is white, and each time it doubles is the same step on the screen. Always
        // the same, so nothing flickers when something comes nearer.
        case 14u: { return straight(vec3f(clamp(log(max(x, 0.3) / 0.3) / log(1000.0), 0.0, 1.0))).x; }
        default: { return x; }
    }
}

fn soften(x: f32) -> f32 {
    let over = (x - 0.7) / 0.3;
    return select(x, 0.7 + 0.3 * over / (over + 1.0), x > 0.7);
}

// `to_rec709` = the rows of the matrix from the primaries of the film.
fn film_light(c: vec3f, kind: f32, to_rec709: array<vec3f, 3>, is_soft: bool) -> vec3f {
    let bent = vec3f(film_curve(kind, c.r), film_curve(kind, c.g), film_curve(kind, c.b));
    let out = vec3f(dot(to_rec709[0], bent), dot(to_rec709[1], bent), dot(to_rec709[2], bent));
    if !is_soft {
        return out;
    }
    // As a whole, after its brightest part, so it keeps its hue.
    let most = max(0.7, max(out.r, max(out.g, out.b)));
    return out * soften(most) / most;
}
