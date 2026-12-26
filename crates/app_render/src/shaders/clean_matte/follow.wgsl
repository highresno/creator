// What was made smaller grows back into the matte it came from, and only along it: hair comes back with the head it is on, a
// speck by itself does not. The other way round for holes. row 0: a texel in uv, how many are looked at each way.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let own = read(picture_0, in.uv);
    var best = own.rg;
    for (var way = 0; way < 8; way++) {
        let turn = f32(way) * 0.7853981634;
        let by = round(vec2f(cos(turn), sin(turn))) * rows[0].xy;
        var low = own.b;
        var high = own.b;
        for (var i = 1; i <= i32(rows[0].z); i++) {
            let there = read(picture_0, in.uv + by * f32(i));
            low = min(low, there.b);
            high = max(high, there.b);
            best = vec2f(max(best.x, min(low, there.r)), min(best.y, max(high, there.g)));
        }
    }
    return vec4f(best, own.b, 1.0);
}
