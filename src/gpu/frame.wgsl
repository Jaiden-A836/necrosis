struct Beam {
    clip: mat4x4f,
    // xyz position, w range
    eye: vec4f,
    // xyz direction, w cosine of the outer edge
    dir: vec4f,
    // rgb brightness, w cosine of the bright middle
    color: vec4f,
}

struct Lamp {
    // xyz position, w reach
    eye: vec4f,
    color: vec4f,
    // Light stops at the walls of its own room.
    low: vec4f,
    high: vec4f,
}

struct Frame {
    clip: mat4x4f,
    unclip: mat4x4f,
    // xyz position, w seconds
    eye: vec4f,
    // rgb colour, w density
    fog: vec4f,
    above: vec4f,
    below: vec4f,
    // rgb multiplier, w saturation
    grade: vec4f,
    // x retro strength, y brightness, z lamp count, w beam haze
    look: vec4f,
    beams: array<Beam, 2>,
    lamps: array<Lamp, 16>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var shadows: texture_depth_2d_array;
@group(0) @binding(2) var shadow_edge: sampler_comparison;

// How much of a beam reaches a point, before distance and angle.
fn unblocked(i: u32, at: vec3f) -> f32 {
    let p = frame.beams[i].clip * vec4f(at, 1.0);
    if p.w <= 0.0 {
        return 0.0;
    }
    let n = p.xyz / p.w;
    let uv = n.xy * vec2f(0.5, -0.5) + 0.5;
    if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        return 0.0;
    }
    return textureSampleCompareLevel(shadows, shadow_edge, uv, i, n.z);
}

// Brightness of a beam at a point it can see.
fn spread(i: u32, at: vec3f) -> f32 {
    let b = frame.beams[i];
    let d = at - b.eye.xyz;
    let far = length(d);
    let along = dot(d / max(far, 1e-4), b.dir.xyz);
    let cone = smoothstep(b.dir.w, b.color.w, along);
    // A cheap torch: hot middle, dim ring, soft spill.
    let hot = 0.55 + 0.45 * smoothstep(mix(b.dir.w, 1.0, 0.72), 1.0, along);
    let edge = saturate(1.0 - far / b.eye.w);
    // Close things, the hands above all, must not burn out to white.
    let near = 0.07 + 0.93 * smoothstep(0.3, 1.25, far);
    // Only falls off past a few metres, so a wall up close keeps its detail.
    return near * cone * hot * edge * edge / (1.15 + 0.14 * far + 0.045 * far * far);
}
