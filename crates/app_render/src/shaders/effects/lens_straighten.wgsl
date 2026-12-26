// row 0: how much farther out the film has it, by the square and by the fourth power of how far from the middle; half the
// diagonal. 1, 2: as in read_edge. 3: what the texture covers in pixels. 4: the middle of the layer in uv.
@fragment
fn main(in: At) -> @location(0) vec4f {
    if is_past(in.uv, rows[1], rows[2]) {
        return read(picture_0, in.uv);
    }
    let q = (in.uv - rows[4].xy) * rows[3].xy / rows[0].z;
    let far = dot(q, q);
    let times = 1.0 + rows[0].x * far + rows[0].y * far * far;
    return read_edge(picture_0, rows[4].xy + (in.uv - rows[4].xy) * times, rows[1], rows[2]);
}
