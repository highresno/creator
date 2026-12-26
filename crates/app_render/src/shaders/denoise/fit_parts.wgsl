// How much a frame that was held up against this one is like it, 0..1: `around` of `differ`. 1 = nothing but noise
// between them.
fn likeness(around: vec4f) -> f32 {
    let broad = around.yzw * around.yzw * 49.0 / max(rows[BROAD].xyz, vec3f(1e-3));
    let changed = dot(broad, vec3f(0.6, 0.2, 0.2));
    return (1.0 - smoothstep(1.7, 3.2, around.x)) * (1.0 - smoothstep(4.0, 10.0, changed));
}
