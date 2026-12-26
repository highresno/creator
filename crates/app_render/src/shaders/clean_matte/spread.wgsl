// Three blurs of what is known, near, farther and far, as one: the near ones count most where they have anything. a = whether
// anything is known at all.
@fragment
fn main(in: At) -> @location(0) vec4f {
    let sum = read(picture_0, in.uv) + 0.05 * read(picture_1, in.uv) + 0.002 * read(picture_2, in.uv);
    return vec4f(sum.rgb / max(sum.a, 1e-7), smoothstep(1e-6, 1e-5, sum.a));
}
