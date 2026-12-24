// Part of the way from one mask to another. row 0: how far.
@fragment
fn main(in: At) -> @location(0) vec4f {
    return mix(read(picture_0, in.uv), read(picture_1, in.uv), rows[0].x);
}
