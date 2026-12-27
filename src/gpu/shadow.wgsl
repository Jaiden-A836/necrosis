@group(0) @binding(0) var<uniform> clip: mat4x4f;

@vertex
fn vertex(@location(0) pos: vec3f) -> @builtin(position) vec4f {
    return clip * vec4f(pos, 1.0);
}
