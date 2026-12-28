@group(1) @binding(0) var paint: texture_2d_array<f32>;
@group(1) @binding(1) var texels: sampler;

struct In {
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tint: vec3f,
    @location(4) layer: u32,
    @location(5) gloss: f32,
    @location(6) glow: f32,
}

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) pos: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tint: vec3f,
    @location(4) @interpolate(flat) layer: u32,
    @location(5) gloss: f32,
    @location(6) glow: f32,
}

@vertex
fn vertex(in: In) -> Out {
    return Out(frame.clip * vec4f(in.pos, 1.0), in.pos, in.normal, in.uv, in.tint, in.layer, in.gloss, in.glow);
}

fn height(uv: vec2f, layer: u32, dx: vec2f, dy: vec2f) -> f32 {
    let c = textureSampleGrad(paint, texels, uv, layer & 255u, dx, dy).rgb;
    return dot(c, vec3f(0.3, 0.6, 0.1));
}

// Tilts the normal by the slope of the texture's brightness, so grout, folds and
// veins catch the light.
fn relief(in: Out, n: vec3f, dx: vec2f, dy: vec2f) -> vec3f {
    let px = dpdx(in.pos);
    let py = dpdy(in.pos);
    let step = 1.0 / 128.0;
    let here = height(in.uv, in.layer, dx, dy);
    let du = height(in.uv + vec2f(step, 0.0), in.layer, dx, dy) - here;
    let dv = height(in.uv + vec2f(0.0, step), in.layer, dx, dy) - here;
    let a = cross(py, n);
    let b = cross(n, px);
    let t = a * dx.x + b * dy.x;
    let s = a * dx.y + b * dy.y;
    let size = max(dot(t, t), dot(s, s));
    if size < 1e-20 {
        return n;
    }
    return normalize(n - (t * du + s * dv) * inverseSqrt(size) * 1.1);
}

fn shine(n: vec3f, to_light: vec3f, to_eye: vec3f, gloss: f32) -> f32 {
    let h = normalize(to_light + to_eye);
    let tight = mix(6.0, 70.0, gloss);
    return pow(max(dot(n, h), 0.0), tight) * gloss * gloss * 1.6;
}

fn lit(in: Out, base: vec3f, gloss: f32, n: vec3f) -> vec3f {
    let view = frame.eye.xyz - in.pos;
    let far = length(view);
    let to_eye = view / max(far, 1e-4);
    var light = mix(frame.below.rgb, frame.above.rgb, n.y * 0.5 + 0.5);
    var glint = vec3f(0.0);

    for (var i = 0u; i < 2u; i++) {
        let b = frame.beams[i];
        if b.eye.w <= 0.0 {
            continue;
        }
        let d = b.eye.xyz - in.pos;
        let l = normalize(d);
        let face = dot(n, l);
        if face <= 0.0 {
            continue;
        }
        let power = b.color.rgb * spread(i, in.pos) * unblocked(i, in.pos + in.normal * 0.03);
        light += power * face;
        glint += power * shine(n, l, to_eye, gloss);
    }
    for (var i = 0u; i < u32(frame.look.z); i++) {
        let lamp = frame.lamps[i];
        if any(in.pos < lamp.low.xyz) || any(in.pos > lamp.high.xyz) {
            continue;
        }
        let d = lamp.eye.xyz - in.pos;
        let near = length(d);
        let l = d / max(near, 1e-4);
        let edge = saturate(1.0 - near / lamp.eye.w);
        let power = lamp.color.rgb * edge * edge / (0.4 + near * near * 0.35);
        // Wrapped a little, as if bounced off the walls.
        light += power * saturate(dot(n, l) * 0.8 + 0.2);
        glint += power * shine(n, l, to_eye, gloss);
    }
    let color = base * light + glint * mix(vec3f(1.0), base, 0.35) + base * in.glow;
    // Thickens with the square of the distance, so nearby things stay crisp.
    let haze = 1.0 - exp(-pow(far * frame.fog.w, 2.0));
    return mix(color, frame.fog.rgb, haze);
}

@fragment
fn solid(in: Out) -> @location(0) vec4f {
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let c = textureSampleGrad(paint, texels, in.uv, in.layer & 255u, dx, dy);
    // Marks are left for the blended pass.
    if (in.layer & 256u) != 0u {
        discard;
    }
    let n = relief(in, normalize(in.normal), dx, dy);
    return vec4f(lit(in, c.rgb * in.tint, in.gloss * c.a, n), 1.0);
}

@fragment
fn stain(in: Out) -> @location(0) vec4f {
    let c = textureSample(paint, texels, in.uv, in.layer & 255u);
    if (in.layer & 256u) == 0u {
        discard;
    }
    // Wet, but not a mirror: a full highlight would turn blood white.
    return vec4f(lit(in, c.rgb * in.tint, in.gloss * 0.45, normalize(in.normal)), c.a);
}
