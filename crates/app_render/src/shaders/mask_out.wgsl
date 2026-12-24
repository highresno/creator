// The part of a mask that lies over a picture, as one user of it wants it. row 0: that part in uv: left, top, width,
// height. row 1: turned inside out, opacity.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let mask = read(picture_0, rows[0].xy + in.uv * rows[0].zw).a;
    return vec4f(select(mask, 1.0 - mask, rows[1].x > 0.5) * rows[1].y);
}
