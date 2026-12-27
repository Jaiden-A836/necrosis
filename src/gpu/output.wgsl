@group(0) @binding(0) var view: texture_2d<f32>;
@group(0) @binding(1) var canvas: texture_2d<f32>;
@group(0) @binding(2) var blocky: sampler;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> Out {
    let p = vec2f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1));
    return Out(vec4f(p, 0.0, 1.0), p * vec2f(0.5, -0.5) + 0.5);
}

@fragment
fn fragment(in: Out) -> @location(0) vec4f {
    let back = textureSample(view, blocky, in.uv).rgb;
    // Alpha here is how see-through the canvas is.
    let front = textureSample(canvas, blocky, in.uv);
    return vec4f(mix(front.rgb, back, front.a), 1.0);
}
