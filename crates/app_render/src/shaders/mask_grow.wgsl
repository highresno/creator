// A mask grows or shrinks by a ring. Some steps with smaller and smaller rings make a round one of any size.
// row 0: the ring's radius in uv, grows (1) or shrinks (-1), turned by.
@fragment
fn main(in: At) -> @location(0) vec4f {
    var edge = read(picture_0, in.uv).a;
    for (var i = 0; i < 16; i++) {
        let turn = (f32(i) + rows[0].w) * 0.39269908;
        let there = read(picture_0, in.uv + vec2f(cos(turn), sin(turn)) * rows[0].xy).a;
        edge = select(min(edge, there), max(edge, there), rows[0].z > 0.0);
    }
    return vec4f(edge);
}
