// Every point becomes the opening of the lens. row 0: radius in texels, blades, rotation, highlights. 1, 2: as in
// read_edge.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let radius = rows[0].x;
    let blade = 6.2831853 / max(rows[0].y, 1.0);
    let reach = i32(ceil(radius));
    var sum = vec4f(0.0);
    var weights = 0.0;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            let d = vec2f(f32(x), f32(y));
            var far = length(d);
            if rows[0].y > 2.5 && far > 0.0 {
                let turned = atan2(d.y, d.x) - rows[0].z;
                let along = turned - blade * floor(turned / blade) - blade * 0.5;
                far *= cos(along) / cos(blade * 0.5);
            }
            var weight = clamp(radius + 0.5 - far, 0.0, 1.0);
            if weight <= 0.0 {
                continue;
            }
            let c = read_edge(picture_0, in.uv + d * rows[2].xy * 2.0, rows[1], rows[2]);
            weight *= 1.0 + rows[0].w * smoothstep(0.6, 1.0, light_of(seen(c)));
            sum += c * weight;
            weights += weight;
        }
    }
    return sum / max(weights, 1e-5);
}
