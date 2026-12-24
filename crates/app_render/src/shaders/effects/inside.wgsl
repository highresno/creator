// picture_1 inside the layer, picture_0 around it. row 0: the layer in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if fills(in.uv, rows[0]) {
        return read(picture_1, in.uv);
    }
    return read(picture_0, in.uv);
}
