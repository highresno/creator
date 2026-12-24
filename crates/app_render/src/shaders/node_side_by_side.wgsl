// What up to four pictures say as numbers, one in each channel. row 0: which of them are there. row 1: alpha instead.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let all = mat4x4f(read(picture_0, in.uv), read(picture_1, in.uv), read(picture_2, in.uv), read(picture_3, in.uv));
    if rows[1].x > 0.5 {
        return vec4f(all[0].a, all[1].a, all[2].a, all[3].a) * rows[0];
    }
    return vec4f(number_of(all[0]), number_of(all[1]), number_of(all[2]), number_of(all[3])) * rows[0];
}
