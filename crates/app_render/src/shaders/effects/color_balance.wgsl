// rows: lift, one over gamma, gain, for red, green and blue.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let c = read(picture_0, in.uv);
    var d = seen(c);
    d = (d + rows[0].rgb * (1.0 - d)) * rows[2].rgb;
    return lit(sign(d) * pow(abs(d), rows[1].rgb), c.a);
}
