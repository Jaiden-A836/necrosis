@group(0) @binding(0) var<uniform> clip: mat4x4f;

@vertex
fn vertex(@location(0) pos: vec3f, @location(4) layer: u32) -> @builtin(position) vec4f {
    // Marks lie on a surface and cast nothing.
    if (layer & 256u) != 0u {
        return vec4f(0.0);
    }
    return clip * vec4f(pos, 1.0);
}
