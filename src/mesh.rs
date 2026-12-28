//! Low-poly models built in code: boxes, panels, lofted limbs and lumpy spheres.

use crate::texture::Tex;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec2, Vec3};
use std::f32::consts::TAU;

/// Set in a vertex's layer when the surface is blended over what is behind it.
pub const DECAL: u32 = 0x100;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Vertex {
    pub pos: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    pub tint: Vec3,
    pub layer: u32,
    /// How wet it looks, 0 to 1.
    pub gloss: f32,
    /// Light it gives off itself.
    pub glow: f32,
}

/// What a surface is made of.
#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub tex: Tex,
    pub tint: Vec3,
    pub gloss: f32,
    pub glow: f32,
    /// Metres covered by one repeat of the texture.
    pub span: f32,
}

impl Skin {
    pub const fn new(tex: Tex, tint: [f32; 3]) -> Self {
        Skin {
            tex,
            tint: Vec3::from_array(tint),
            gloss: 0.1,
            glow: 0.0,
            span: 1.0,
        }
    }
    pub const fn gloss(mut self, gloss: f32) -> Self {
        self.gloss = gloss;
        self
    }
    pub const fn glow(mut self, glow: f32) -> Self {
        self.glow = glow;
        self
    }
    pub const fn span(mut self, span: f32) -> Self {
        self.span = span;
        self
    }
    /// The same surface with its colour multiplied.
    pub fn shade(mut self, by: f32) -> Self {
        self.tint *= by;
        self
    }
    fn vertex(&self, pos: Vec3, normal: Vec3, uv: Vec2) -> Vertex {
        Vertex {
            pos,
            normal,
            uv,
            tint: self.tint,
            layer: self.tex as u32,
            gloss: self.gloss,
            glow: self.glow,
        }
    }
}

/// One cross-section of a lofted shape.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: Vec3,
    /// Half width and half depth.
    pub size: Vec2,
}

pub fn ring(x: f32, y: f32, z: f32, w: f32, d: f32) -> Ring {
    Ring {
        at: Vec3::new(x, y, z),
        size: Vec2::new(w, d),
    }
}

/// Triangles, counter-clockwise from outside.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// Adds a moved copy of `other`.
    pub fn add(&mut self, other: &Mesh, place: Mat4) {
        let base = self.vertices.len() as u32;
        // Scales here are uniform or close to it, so normals survive the plain matrix.
        let turn = Mat3::from_mat4(place);
        self.vertices.extend(other.vertices.iter().map(|v| Vertex {
            pos: place.transform_point3(v.pos),
            normal: (turn * v.normal).normalize_or_zero(),
            ..*v
        }));
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// A flat panel from `corner` along `u` and `v`, facing `u` x `v`. Large ones
    /// are cut into cells so that vertex shading has something to hold on to.
    pub fn panel(&mut self, corner: Vec3, u: Vec3, v: Vec3, skin: Skin) {
        let normal = u.cross(v).normalize_or_zero();
        let (nu, nv) = (cells(u.length()), cells(v.length()));
        // Textures line up across panels because they are laid out by world position.
        let along = |p: Vec3, axis: Vec3| p.dot(axis.normalize_or_zero()) / skin.span;
        let base = self.vertices.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let p = corner + u * (i as f32 / nu as f32) + v * (j as f32 / nv as f32);
                let uv = Vec2::new(along(p, u), -along(p, v));
                self.vertices.push(skin.vertex(p, normal, uv));
            }
        }
        self.grid(base, nu, nv);
    }

    /// A panel showing the whole texture once, for signs, papers and stains.
    pub fn decal(&mut self, corner: Vec3, u: Vec3, v: Vec3, skin: Skin) {
        let normal = u.cross(v).normalize_or_zero();
        let base = self.vertices.len() as u32;
        // Textures whose alpha is opacity are blended on in their own pass.
        let mark = if skin.tex as u32 >= Tex::Blood as u32 {
            DECAL
        } else {
            0
        };
        for (a, b) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let uv = Vec2::new(a, 1.0 - b);
            let mut vertex = skin.vertex(corner + u * a + v * b, normal, uv);
            vertex.layer |= mark;
            self.vertices.push(vertex);
        }
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u32| i + base));
    }

    fn grid(&mut self, base: u32, nu: u32, nv: u32) {
        for j in 0..nv {
            for i in 0..nu {
                let a = base + j * (nu + 1) + i;
                let b = a + nu + 1;
                self.indices.extend([a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }

    /// An upright box, `place`d as a whole.
    pub fn block(&mut self, size: Vec3, place: Mat4, skin: Skin) {
        let mut m = Mesh::new();
        let h = size * 0.5;
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        for k in 0..3 {
            for sign in [-1.0, 1.0] {
                let n = axes[k] * sign;
                let (mut u, mut v) = (axes[(k + 1) % 3], axes[(k + 2) % 3]);
                // Keep textures upright on the sides.
                if k == 0 {
                    (u, v) = (v, u);
                }
                if u.cross(v).dot(n) < 0.0 {
                    u = -u;
                }
                let corner = n * h - u * h.dot(u.abs()) - v * h.dot(v.abs());
                m.panel(corner, u * size.dot(u.abs()), v * size.dot(v.abs()), skin);
            }
        }
        self.add(&m, place);
    }

    /// A tube through `rings`, closed at both ends, with smooth sides.
    pub fn loft(&mut self, rings: &[Ring], sides: u32, skin: Skin) {
        let base = self.vertices.len() as u32;
        let mut run = 0.0;
        for (j, r) in rings.iter().enumerate() {
            if j > 0 {
                run += r.at.distance(rings[j - 1].at);
            }
            let ahead = rings[(j + 1).min(rings.len() - 1)].at - rings[j.saturating_sub(1)].at;
            let axis = ahead.normalize_or(Vec3::Y);
            // A frame across the tube; limbs hang down Y, so X stays X.
            let side = Vec3::X.reject_from(axis).normalize_or(Vec3::Z);
            let front = side.cross(axis);
            let around = r.size.element_sum() * std::f32::consts::PI;
            // Whole repeats around, so there is no seam.
            let repeats = (around / skin.span).round().max(1.0);
            for i in 0..=sides {
                let t = i as f32 / sides as f32;
                let (s, c) = (t * TAU).sin_cos();
                let p = r.at + side * (c * r.size.x) + front * (s * r.size.y);
                let uv = Vec2::new(t * repeats, run / skin.span);
                self.vertices.push(skin.vertex(p, Vec3::ZERO, uv));
            }
        }
        let start = self.indices.len();
        self.grid(base, sides, rings.len() as u32 - 1);
        for (j, up) in [(0, false), (rings.len() - 1, true)] {
            let hub = self.vertices.len() as u32;
            self.vertices
                .push(skin.vertex(rings[j].at, Vec3::ZERO, Vec2::splat(0.5)));
            let first = base + j as u32 * (sides + 1);
            for i in 0..sides {
                let (a, b) = (first + i, first + i + 1);
                self.indices
                    .extend(if up { [hub, a, b] } else { [hub, b, a] });
            }
        }
        // Wind outward whichever way the rings run.
        let middle = rings.iter().map(|r| r.at).sum::<Vec3>() / rings.len() as f32;
        self.face_out(start, middle);
        self.smooth(base as usize, start);
    }

    /// Flips every new triangle if the shape came out inside out.
    fn face_out(&mut self, start: usize, middle: Vec3) {
        let mut volume = 0.0;
        for t in self.indices[start..].as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| self.vertices[i as usize].pos - middle);
            volume += a.dot(b.cross(c));
        }
        if volume < 0.0 {
            for t in self.indices[start..].as_chunks_mut::<3>().0 {
                t.swap(1, 2);
            }
        }
    }

    /// A sphere of directions pushed out to whatever `shape` returns: position,
    /// tint multiplier and gloss.
    pub fn lump(
        &mut self,
        around: u32,
        down: u32,
        skin: Skin,
        shape: impl Fn(Vec3) -> (Vec3, Vec3, f32),
    ) {
        let base = self.vertices.len();
        for j in 0..=down {
            let (wide, y) = (std::f32::consts::PI * j as f32 / down as f32).sin_cos();
            for i in 0..=around {
                // The seam runs up the back.
                let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
                let (p, tint, gloss) = shape(Vec3::new(s * wide, y, c * wide));
                let uv = Vec2::new(2.0 * i as f32 / around as f32, j as f32 / down as f32);
                let mut v = skin.vertex(p, Vec3::ZERO, uv);
                v.tint *= tint;
                v.gloss = gloss;
                self.vertices.push(v);
            }
        }
        let start = self.indices.len();
        self.grid(base as u32, around, down);
        let ends = [base, self.vertices.len() - 1].map(|i| self.vertices[i].pos);
        self.face_out(start, ends[0].midpoint(ends[1]));
        self.smooth(base, start);
    }

    /// Shares normals between vertices in the same place, so seams do not show.
    fn smooth(&mut self, from: usize, start: usize) {
        let mut sums = vec![Vec3::ZERO; self.vertices.len() - from];
        for t in self.indices[start..].as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| self.vertices[i as usize].pos);
            let n = (b - a).cross(c - a);
            for &i in t {
                sums[i as usize - from] += n;
            }
        }
        let mut shared: std::collections::HashMap<[i32; 3], Vec3> = Default::default();
        let spot = |p: Vec3| (p * 20_000.0).round().as_ivec3().to_array();
        for (v, n) in self.vertices[from..].iter().zip(&sums) {
            *shared.entry(spot(v.pos)).or_default() += *n;
        }
        for v in &mut self.vertices[from..] {
            v.normal = shared[&spot(v.pos)].normalize_or(Vec3::Y);
        }
    }

    /// Multiplies vertex colours by whatever `shade` returns for a position.
    pub fn paint(&mut self, shade: impl Fn(Vec3) -> Vec3) {
        for v in &mut self.vertices {
            v.tint *= shade(v.pos);
        }
    }
}

fn cells(length: f32) -> u32 {
    ((length / 0.7).ceil() as u32).clamp(1, 24)
}

/// Rotation from `yaw` (zero faces north, down -Z) at a point.
pub fn place(at: Vec3, yaw: f32) -> Mat4 {
    Mat4::from_translation(at) * Mat4::from_rotation_y(-yaw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_out(m: &Mesh) -> bool {
        let middle = m.vertices.iter().map(|v| v.pos).sum::<Vec3>() / m.vertices.len() as f32;
        m.indices.as_chunks::<3>().0.iter().all(|t| {
            let [a, b, c] = t.map(|i| m.vertices[i as usize]);
            let n = (b.pos - a.pos).cross(c.pos - a.pos);
            // Triangles at the poles have no area.
            n.length() < 1e-9 || n.dot(a.pos + b.pos + c.pos - middle * 3.0) > -1e-6
        })
    }

    #[test]
    fn shapes_face_outward() {
        let skin = Skin::new(Tex::Plain, [1.0; 3]);
        let mut block = Mesh::new();
        block.block(Vec3::new(1.0, 2.0, 3.0), Mat4::IDENTITY, skin);
        assert!(faces_out(&block));
        for flip in [1.0, -1.0] {
            let mut tube = Mesh::new();
            let rings = [0.0, 0.5, 1.0].map(|y| ring(0.0, y * flip, 0.0, 0.2, 0.1));
            tube.loft(&rings, 8, skin);
            assert!(faces_out(&tube));
        }
        let mut ball = Mesh::new();
        ball.lump(8, 6, skin, |d| (d, Vec3::ONE, 0.0));
        assert!(faces_out(&ball));
        assert!(ball.vertices.iter().all(|v| v.normal.dot(v.pos) > 0.9));
    }
}
