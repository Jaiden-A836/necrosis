@group(1) @binding(0) var scene: texture_2d<f32>;
@group(1) @binding(1) var depth: texture_depth_2d;

@vertex
fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32(i32(i & 1u) * 4 - 1), f32(i32(i >> 1u) * 4 - 1), 0.0, 1.0);
}

fn world(at: vec2i, size: vec2f) -> vec3f {
    let z = textureLoad(depth, clamp(at, vec2i(0), vec2i(size) - 1), 0);
    let n = (vec2f(at) + 0.5) / size * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let p = frame.unclip * vec4f(n, z, 1.0);
    return p.xyz / p.w;
}

fn hash(p: vec2f) -> f32 {
    let q = fract(p * vec2f(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x * 17.0);
}

// Darkening where surfaces meet.
fn crevice(at: vec2i, size: vec2f, p: vec3f) -> f32 {
    // The nearer neighbour each way keeps normals clean at outlines.
    let l = p - world(at - vec2i(1, 0), size);
    let r = world(at + vec2i(1, 0), size) - p;
    let u = p - world(at - vec2i(0, 1), size);
    let d = world(at + vec2i(0, 1), size) - p;
    let across = select(r, l, dot(l, l) < dot(r, r));
    let down = select(d, u, dot(u, u) < dot(d, d));
    let n = normalize(cross(down, across));
    let far = distance(p, frame.eye.xyz);
    let reach = clamp(size.y * 0.55 / max(far, 0.5), 3.0, 60.0);
    let spin = hash(vec2f(at)) * 6.283;
    var shut = 0.0;
    for (var i = 0; i < 12; i++) {
        let a = spin + f32(i) * 2.4;
        let q = at + vec2i(vec2f(cos(a), sin(a)) * reach * sqrt((f32(i) + 0.5) / 12.0));
        let v = world(q, size) - p;
        let d2 = dot(v, v);
        shut += max(dot(v, n) - 0.02, 0.0) / (d2 + 0.02) * smoothstep(0.7, 0.2, sqrt(d2));
    }
    return saturate(1.0 - shut / 12.0 * 0.42);
}

// Dust in the beams, walked from the eye to the first surface.
fn dust(at: vec2i, p: vec3f) -> vec3f {
    let ray = p - frame.eye.xyz;
    let far = min(length(ray), 14.0);
    let dir = normalize(ray);
    var sum = vec3f(0.0);
    let jitter = hash(vec2f(at) + fract(frame.eye.w) * 61.0);
    for (var i = 0; i < 20; i++) {
        let q = frame.eye.xyz + dir * far * (f32(i) + jitter) / 20.0;
        for (var b = 0u; b < 2u; b++) {
            if frame.beams[b].eye.w > 0.0 {
                sum += frame.beams[b].color.rgb * spread(b, q) * unblocked(b, q);
            }
        }
    }
    return sum * far / 20.0 * frame.look.w * 0.006;
}

fn film(x: vec3f) -> vec3f {
    return saturate(x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14));
}

const BAYER = array<f32, 16>(0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.);

@fragment
fn fragment(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let at = vec2i(pos.xy);
    let size = vec2f(textureDimensions(scene));
    let retro = frame.look.x;
    let p = world(at, size);
    var c = textureLoad(scene, at, 0).rgb * crevice(at, size, p) + dust(at, p);

    // A little bleed around bright things.
    var halo = vec3f(0.0);
    for (var i = 0; i < 12; i++) {
        let a = f32(i) * 2.4;
        let q = at + vec2i(vec2f(cos(a), sin(a)) * (1.5 + f32(i) * 0.9));
        halo += max(textureLoad(scene, clamp(q, vec2i(0), vec2i(size) - 1), 0).rgb - 0.7, vec3f(0.0));
    }
    c += min(halo / 12.0, vec3f(1.5)) * 0.5;

    c = film(c * frame.look.y);
    let grey = dot(c, vec3f(0.3, 0.6, 0.1));
    c = saturate(mix(vec3f(grey), c, frame.grade.w) * frame.grade.rgb);
    c = pow(c, vec3f(1.0 / 2.2));
    let uv = pos.xy / size - 0.5;
    c *= 1.0 - dot(uv, uv) * 0.75;

    let grain = hash(pos.xy + fract(frame.eye.w * 7.0) * 97.0) - 0.5;
    c += grain * 0.045 * retro;
    // Fewer colours, with the steps between them broken up by a pattern.
    let levels = mix(255.0, 40.0, retro);
    let mask = (BAYER[(at.y & 3) * 4 + (at.x & 3)] + 0.5) / 16.0;
    return vec4f(floor(saturate(c) * levels + mask) / levels, 1.0);
}
