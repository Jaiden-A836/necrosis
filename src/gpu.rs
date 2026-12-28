//! Draws the 3D view on the graphics card at a low resolution, scales it up and
//! lays the canvas over it. Works with a window or without one.

use crate::gfx::{rgb, Canvas};
use crate::mesh::{Mesh, Vertex};
use crate::texture::{self, LAYERS, SIZE};
use bytemuck::{Pod, Zeroable};
use glam::camera::rh::{proj::directx as projection, view};
use glam::{Mat4, Vec3, Vec4};
use std::sync::Arc;
use wgpu::util::DeviceExt;

/// Rows of the 3D view, roughly: it is always a whole fraction of the output.
const ROWS: u32 = 360;
const SHADOW: u32 = 1024;
const BEAMS: usize = 2;
const LAMPS: usize = 16;
const HDR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const FLAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub eye: Vec3,
    pub target: Vec3,
    /// Vertical field of view in degrees.
    pub fov: f32,
}

/// A cone of light that casts shadows.
#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub eye: Vec3,
    pub dir: Vec3,
    pub color: Vec3,
    pub range: f32,
    /// Half angle in degrees.
    pub spread: f32,
}

/// A light without shadows, kept inside the box of its room.
#[derive(Clone, Copy, Debug)]
pub struct Lamp {
    pub eye: Vec3,
    pub color: Vec3,
    pub reach: f32,
    pub low: Vec3,
    pub high: Vec3,
}

/// Fog, ambient light and colour grade of a place.
#[derive(Clone, Copy, Debug)]
pub struct Air {
    pub fog: Vec3,
    pub thickness: f32,
    pub above: Vec3,
    pub below: Vec3,
    pub grade: Vec3,
    pub saturation: f32,
    /// How much dust shows up in beams.
    pub dust: f32,
}

/// Everything in one frame of the 3D view.
#[derive(Clone, Debug)]
pub struct World {
    pub camera: Camera,
    /// Geometry that stays put; uploaded again only when it is a different `Arc`.
    pub fixed: Arc<Mesh>,
    pub moving: Mesh,
    /// See-through marks laid over solid surfaces.
    pub stains: Mesh,
    /// The flashlight, then the nearest working lamp.
    pub beams: [Option<Beam>; BEAMS],
    pub lamps: Vec<Lamp>,
    pub air: Air,
    pub time: f32,
    /// Strength of the retro filter, 0 to 1.
    pub retro: f32,
    pub brightness: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawBeam {
    clip: Mat4,
    eye: Vec4,
    dir: Vec4,
    color: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawLamp {
    eye: Vec4,
    color: Vec4,
    low: Vec4,
    high: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct RawFrame {
    clip: Mat4,
    unclip: Mat4,
    eye: Vec4,
    fog: Vec4,
    above: Vec4,
    below: Vec4,
    grade: Vec4,
    look: Vec4,
    beams: [RawBeam; BEAMS],
    lamps: [RawLamp; LAMPS],
}

impl RawFrame {
    fn new(w: &World, aspect: f32) -> Self {
        let c = &w.camera;
        let project = projection::perspective(c.fov.to_radians(), aspect, 0.05, 80.0);
        let clip = project * view::look_at_mat4(c.eye, c.target, Vec3::Y);
        let mut raw = RawFrame {
            clip,
            unclip: clip.inverse(),
            eye: c.eye.extend(w.time),
            fog: w.air.fog.extend(w.air.thickness),
            above: w.air.above.extend(0.0),
            below: w.air.below.extend(0.0),
            grade: w.air.grade.extend(w.air.saturation),
            look: Vec4::new(
                w.retro,
                w.brightness,
                w.lamps.len().min(LAMPS) as f32,
                w.air.dust,
            ),
            beams: Zeroable::zeroed(),
            lamps: Zeroable::zeroed(),
        };
        for (i, (to, beam)) in raw.beams.iter_mut().zip(&w.beams).enumerate() {
            let Some(b) = beam else { continue };
            let up = if b.dir.y.abs() > 0.95 {
                Vec3::X
            } else {
                Vec3::Y
            };
            let angle = (b.spread * 2.0 + 4.0).min(170.0).to_radians();
            let half = b.spread.to_radians();
            // The torch starts past the hands, so what Rick holds casts no shadow.
            let near = if i == 0 { 0.9 } else { 0.08 };
            *to = RawBeam {
                clip: projection::perspective(angle, 1.0, near, b.range)
                    * view::look_to_mat4(b.eye, b.dir.normalize(), up),
                eye: b.eye.extend(b.range),
                dir: b.dir.normalize().extend(half.cos()),
                color: b.color.extend((half * 0.45).cos()),
            };
        }
        for (to, l) in raw.lamps.iter_mut().zip(&w.lamps) {
            *to = RawLamp {
                eye: l.eye.extend(l.reach),
                color: l.color.extend(0.0),
                low: l.low.extend(0.0),
                high: l.high.extend(0.0),
            };
        }
        raw
    }
}

/// A mesh on the graphics card, with room to grow.
struct Buffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

impl Buffers {
    fn new(device: &wgpu::Device, vertices: u64, indices: u64) -> Self {
        let make = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Buffers {
            vertices: make(vertices, wgpu::BufferUsages::VERTEX),
            indices: make(indices, wgpu::BufferUsages::INDEX),
            count: 0,
        }
    }

    fn fill(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, mesh: &Mesh) {
        let v: &[u8] = bytemuck::cast_slice(&mesh.vertices);
        let i: &[u8] = bytemuck::cast_slice(&mesh.indices);
        if v.len() as u64 > self.vertices.size() || i.len() as u64 > self.indices.size() {
            *self = Buffers::new(
                device,
                (v.len() as u64).next_power_of_two(),
                (i.len() as u64).next_power_of_two(),
            );
        }
        self.count = mesh.indices.len() as u32;
        if self.count > 0 {
            queue.write_buffer(&self.vertices, 0, v);
            queue.write_buffer(&self.indices, 0, i);
        }
    }

    fn draw(&self, pass: &mut wgpu::RenderPass) {
        if self.count > 0 {
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
    }
}

/// The pictures a frame passes through, sized to the output.
struct Pictures {
    output: (u32, u32),
    canvas_size: (u32, u32),
    small: (u32, u32),
    hdr: wgpu::TextureView,
    depth: wgpu::TextureView,
    flat: wgpu::TextureView,
    canvas: wgpu::Texture,
    finish: wgpu::BindGroup,
    result: wgpu::BindGroup,
}

pub struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    solid: wgpu::RenderPipeline,
    stain: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    finish: wgpu::RenderPipeline,
    result: wgpu::RenderPipeline,
    frame: wgpu::Buffer,
    /// The frame alone while shadows are drawn, then the frame with shadows.
    frame_group: wgpu::BindGroup,
    paint_group: wgpu::BindGroup,
    beam_clips: Vec<(wgpu::Buffer, wgpu::BindGroup, wgpu::TextureView)>,
    finish_layout: wgpu::BindGroupLayout,
    result_layout: wgpu::BindGroupLayout,
    blocky: wgpu::Sampler,
    fixed: Buffers,
    fixed_mesh: Option<Arc<Mesh>>,
    moving: Buffers,
    stains: Buffers,
    pictures: Option<Pictures>,
}

fn picture(
    device: &wgpu::Device,
    (width, height, layers): (u32, u32, u32),
    format: wgpu::TextureFormat,
    mips: u32,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: layers,
        },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

fn texture_entry(
    binding: u32,
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32, kind: wgpu::SamplerBindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(kind),
        count: None,
    }
}

fn uniform_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn layout(device: &wgpu::Device, entries: &[wgpu::BindGroupLayoutEntry]) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries,
    })
}

fn group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    resources: Vec<wgpu::BindingResource>,
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
        .into_iter()
        .enumerate()
        .map(|(i, resource)| wgpu::BindGroupEntry {
            binding: i as u32,
            resource,
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &entries,
    })
}

/// How a pipeline treats the depth buffer.
#[derive(Clone, Copy, PartialEq)]
enum Depth {
    None,
    Write,
    /// Marks on a surface: tested, pulled forward, not written.
    Decal,
    /// Pushed back a little so surfaces do not shadow themselves.
    Shadow,
}

struct Recipe<'a> {
    code: String,
    fragment: Option<(&'a str, wgpu::TextureFormat)>,
    groups: &'a [&'a wgpu::BindGroupLayout],
    meshes: bool,
    depth: Depth,
}

fn pipeline(device: &wgpu::Device, recipe: Recipe) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(recipe.code.into()),
    });
    let groups: Vec<_> = recipe.groups.iter().map(|g| Some(*g)).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let attributes = wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x3,
        4 => Uint32, 5 => Float32, 6 => Float32
    ];
    let buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &attributes,
    })];
    let bias = |constant, slope_scale| wgpu::DepthBiasState {
        constant,
        slope_scale,
        clamp: 0.0,
    };
    let depth_stencil = (recipe.depth != Depth::None).then(|| wgpu::DepthStencilState {
        format: DEPTH,
        depth_write_enabled: Some(recipe.depth != Depth::Decal),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: Default::default(),
        bias: match recipe.depth {
            Depth::Decal => bias(-4, -1.0),
            Depth::Shadow => bias(2, 2.0),
            _ => bias(0, 0.0),
        },
    });
    let targets = [recipe.fragment.map(|(_, format)| wgpu::ColorTargetState {
        format,
        blend: (recipe.depth == Depth::Decal).then_some(wgpu::BlendState::ALPHA_BLENDING),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex"),
            compilation_options: Default::default(),
            buffers: if recipe.meshes { &buffers } else { &[] },
        },
        primitive: wgpu::PrimitiveState {
            cull_mode: recipe.meshes.then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil,
        multisample: Default::default(),
        fragment: recipe.fragment.map(|(entry, _)| wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

/// Paints every texture, a few at a time, and uploads them as one array.
fn paint_all(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    let size = SIZE as u32;
    let array = picture(
        device,
        (size, size, LAYERS.len() as u32),
        wgpu::TextureFormat::Rgba8UnormSrgb,
        size.ilog2() + 1,
        wgpu::TextureUsages::COPY_DST,
    );
    std::thread::scope(|s| {
        let painted: Vec<_> = LAYERS
            .chunks(LAYERS.len().div_ceil(4))
            .map(|some| {
                s.spawn(move || some.iter().map(|&t| texture::paint(t)).collect::<Vec<_>>())
            })
            .collect();
        let layers = painted.into_iter().flat_map(|t| match t.join() {
            Ok(layers) => layers,
            Err(e) => std::panic::resume_unwind(e),
        });
        for (z, levels) in layers.enumerate() {
            for (mip, level) in levels.iter().enumerate() {
                let side = size >> mip;
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &array,
                        mip_level: mip as u32,
                        origin: wgpu::Origin3d {
                            x: 0,
                            y: 0,
                            z: z as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(level),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(side * 4),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: side,
                        height: side,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    });
    array.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

impl Gpu {
    pub fn headless() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        Self::new(&instance, None)
    }

    pub fn for_window(window: Arc<winit::window::Window>) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let size = window.inner_size();
        let surface = instance
            .create_surface(window)
            .map_err(|e| format!("cannot draw in the window: {e}"))?;
        Self::new(&instance, Some((surface, size.width, size.height)))
    }

    fn new(
        instance: &wgpu::Instance,
        surface: Option<(wgpu::Surface<'static>, u32, u32)>,
    ) -> Result<Self, String> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface.as_ref().map(|s| &s.0),
            ..Default::default()
        }))
        .map_err(|e| format!("no usable graphics card: {e}"))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
            .map_err(|e| format!("cannot use the graphics card: {e}"))?;

        let surface = match surface {
            None => None,
            Some((s, w, h)) => {
                let mut config = s
                    .get_default_config(&adapter, w.max(1), h.max(1))
                    .ok_or("the graphics card cannot draw in this window")?;
                // Colours are already encoded for the screen.
                config.format = config.format.remove_srgb_suffix();
                config.present_mode = wgpu::PresentMode::AutoVsync;
                s.configure(&device, &config);
                Some((s, config))
            }
        };
        let output = surface.as_ref().map_or(FLAT, |(_, c)| c.format);

        let float = wgpu::TextureSampleType::Float { filterable: true };
        let (d2, array) = (
            wgpu::TextureViewDimension::D2,
            wgpu::TextureViewDimension::D2Array,
        );
        let filtering = wgpu::SamplerBindingType::Filtering;
        let clip_layout = layout(&device, &[uniform_entry()]);
        let frame_layout = layout(
            &device,
            &[
                uniform_entry(),
                texture_entry(1, wgpu::TextureSampleType::Depth, array),
                sampler_entry(2, wgpu::SamplerBindingType::Comparison),
            ],
        );
        let paint_layout = layout(
            &device,
            &[texture_entry(0, float, array), sampler_entry(1, filtering)],
        );
        let finish_layout = layout(
            &device,
            &[
                texture_entry(0, float, d2),
                texture_entry(1, wgpu::TextureSampleType::Depth, d2),
            ],
        );
        let result_layout = layout(
            &device,
            &[
                texture_entry(0, float, d2),
                texture_entry(1, float, d2),
                sampler_entry(2, filtering),
            ],
        );

        let shared = include_str!("gpu/frame.wgsl");
        let scene = format!("{shared}{}", include_str!("gpu/scene.wgsl"));
        let scene_groups = [&frame_layout, &paint_layout];
        let solid = pipeline(
            &device,
            Recipe {
                code: scene.clone(),
                fragment: Some(("solid", HDR)),
                groups: &scene_groups,
                meshes: true,
                depth: Depth::Write,
            },
        );
        let stain = pipeline(
            &device,
            Recipe {
                code: scene,
                fragment: Some(("stain", HDR)),
                groups: &scene_groups,
                meshes: true,
                depth: Depth::Decal,
            },
        );
        let shadow = pipeline(
            &device,
            Recipe {
                code: include_str!("gpu/shadow.wgsl").into(),
                fragment: None,
                groups: &[&clip_layout],
                meshes: true,
                depth: Depth::Shadow,
            },
        );
        let finish = pipeline(
            &device,
            Recipe {
                code: format!("{shared}{}", include_str!("gpu/finish.wgsl")),
                fragment: Some(("fragment", FLAT)),
                groups: &[&frame_layout, &finish_layout],
                meshes: false,
                depth: Depth::None,
            },
        );
        let result = pipeline(
            &device,
            Recipe {
                code: include_str!("gpu/output.wgsl").into(),
                fragment: Some(("fragment", output)),
                groups: &[&result_layout],
                meshes: false,
                depth: Depth::None,
            },
        );

        let blocky = device.create_sampler(&Default::default());
        let texels = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let edge = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });
        let paint = paint_all(&device, &queue);
        let shadows = picture(
            &device,
            (SHADOW, SHADOW, BEAMS as u32),
            DEPTH,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT,
        );
        let uniform = |size: usize| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: &vec![0; size],
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let frame = uniform(size_of::<RawFrame>());
        let beam_clips = (0..BEAMS as u32)
            .map(|i| {
                let clip = uniform(size_of::<Mat4>());
                let bound = group(&device, &clip_layout, vec![clip.as_entire_binding()]);
                let view = shadows.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(d2),
                    base_array_layer: i,
                    array_layer_count: Some(1),
                    ..Default::default()
                });
                (clip, bound, view)
            })
            .collect();
        let shadow_view = shadows.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(array),
            ..Default::default()
        });
        let frame_group = group(
            &device,
            &frame_layout,
            vec![
                frame.as_entire_binding(),
                wgpu::BindingResource::TextureView(&shadow_view),
                wgpu::BindingResource::Sampler(&edge),
            ],
        );
        let paint_group = group(
            &device,
            &paint_layout,
            vec![
                wgpu::BindingResource::TextureView(&paint),
                wgpu::BindingResource::Sampler(&texels),
            ],
        );
        Ok(Gpu {
            fixed: Buffers::new(&device, 1 << 20, 1 << 18),
            moving: Buffers::new(&device, 1 << 20, 1 << 18),
            stains: Buffers::new(&device, 1 << 16, 1 << 14),
            device,
            queue,
            surface,
            solid,
            stain,
            shadow,
            finish,
            result,
            frame,
            frame_group,
            paint_group,
            beam_clips,
            finish_layout,
            result_layout,
            blocky,
            fixed_mesh: None,
            pictures: None,
        })
    }

    fn resize(&mut self, output: (u32, u32), canvas_size: (u32, u32)) {
        if self
            .pictures
            .as_ref()
            .is_some_and(|p| p.output == output && p.canvas_size == canvas_size)
        {
            return;
        }
        let zoom = ((output.1 as f32 / ROWS as f32).round() as u32).max(1);
        let small = (
            output.0.div_ceil(zoom).max(1),
            output.1.div_ceil(zoom).max(1),
        );
        let drawn = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let make = |format| {
            picture(&self.device, (small.0, small.1, 1), format, 1, drawn)
                .create_view(&Default::default())
        };
        let (hdr, depth, flat) = (make(HDR), make(DEPTH), make(FLAT));
        let canvas = picture(
            &self.device,
            (canvas_size.0, canvas_size.1, 1),
            wgpu::TextureFormat::Bgra8Unorm,
            1,
            wgpu::TextureUsages::COPY_DST,
        );
        let finish = group(
            &self.device,
            &self.finish_layout,
            vec![
                wgpu::BindingResource::TextureView(&hdr),
                wgpu::BindingResource::TextureView(&depth),
            ],
        );
        let result = group(
            &self.device,
            &self.result_layout,
            vec![
                wgpu::BindingResource::TextureView(&flat),
                wgpu::BindingResource::TextureView(&canvas.create_view(&Default::default())),
                wgpu::BindingResource::Sampler(&self.blocky),
            ],
        );
        self.pictures = Some(Pictures {
            output,
            canvas_size,
            small,
            hdr,
            depth,
            flat,
            canvas,
            finish,
            result,
        });
    }

    fn upload(&mut self, world: &World, small: (u32, u32)) {
        let raw = RawFrame::new(world, small.0 as f32 / small.1 as f32);
        self.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&raw));
        for (beam, (clip, ..)) in raw.beams.iter().zip(&self.beam_clips) {
            self.queue
                .write_buffer(clip, 0, bytemuck::bytes_of(&beam.clip));
        }
        let same = |m: &Arc<Mesh>| Arc::ptr_eq(m, &world.fixed);
        if !self.fixed_mesh.as_ref().is_some_and(same) {
            self.fixed.fill(&self.device, &self.queue, &world.fixed);
            self.fixed_mesh = Some(world.fixed.clone());
        }
        self.moving.fill(&self.device, &self.queue, &world.moving);
        self.stains.fill(&self.device, &self.queue, &world.stains);
    }

    fn draw(
        &mut self,
        world: Option<&World>,
        canvas: &Canvas,
        to: &wgpu::TextureView,
        output: (u32, u32),
    ) {
        self.resize(output, (canvas.w as u32, canvas.h as u32));
        let Some(small) = self.pictures.as_ref().map(|p| p.small) else {
            return;
        };
        if let Some(world) = world {
            self.upload(world, small);
        }
        let Some(p) = &self.pictures else { return };
        self.queue.write_texture(
            p.canvas.as_image_copy(),
            bytemuck::cast_slice(&canvas.px),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(canvas.w as u32 * 4),
                rows_per_image: None,
            },
            p.canvas.size(),
        );
        let mut commands = self.device.create_command_encoder(&Default::default());
        if let Some(world) = world {
            self.draw_world(&mut commands, world, p);
        }
        let mut pass = begin(&mut commands, Some(to), None);
        pass.set_pipeline(&self.result);
        pass.set_bind_group(0, &p.result, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        self.queue.submit([commands.finish()]);
    }

    fn draw_world(&self, commands: &mut wgpu::CommandEncoder, world: &World, p: &Pictures) {
        for (beam, (_, clip, view)) in world.beams.iter().zip(&self.beam_clips) {
            let mut pass = begin(commands, None, Some(view));
            if beam.is_some() {
                pass.set_pipeline(&self.shadow);
                pass.set_bind_group(0, clip, &[]);
                self.fixed.draw(&mut pass);
                self.moving.draw(&mut pass);
            }
        }
        let mut pass = begin(commands, Some(&p.hdr), Some(&p.depth));
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &self.paint_group, &[]);
        pass.set_pipeline(&self.solid);
        self.fixed.draw(&mut pass);
        self.moving.draw(&mut pass);
        pass.set_pipeline(&self.stain);
        self.fixed.draw(&mut pass);
        self.moving.draw(&mut pass);
        self.stains.draw(&mut pass);
        drop(pass);

        let mut pass = begin(commands, Some(&p.flat), None);
        pass.set_pipeline(&self.finish);
        pass.set_bind_group(0, &self.frame_group, &[]);
        pass.set_bind_group(1, &p.finish, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Draws to the window. Skips the frame when the window cannot be drawn to.
    pub fn show(
        &mut self,
        world: Option<&World>,
        canvas: &Canvas,
        size: (u32, u32),
    ) -> Result<(), String> {
        let Some((surface, config)) = &mut self.surface else {
            return Err("there is no window to draw in".into());
        };
        if size.0 == 0 || size.1 == 0 {
            return Ok(());
        }
        if (config.width, config.height) != size {
            (config.width, config.height) = size;
            surface.configure(&self.device, config);
        }
        use wgpu::CurrentSurfaceTexture as Next;
        let next = match surface.get_current_texture() {
            Next::Success(t) | Next::Suboptimal(t) => t,
            Next::Timeout => return Ok(()),
            Next::Occluded => {
                // Nothing paces the loop while the window is covered.
                std::thread::sleep(std::time::Duration::from_millis(16));
                return Ok(());
            }
            Next::Outdated => {
                surface.configure(&self.device, config);
                return Ok(());
            }
            Next::Lost | Next::Validation => return Err("the graphics card stopped".into()),
        };
        let view = next.texture.create_view(&Default::default());
        self.draw(world, canvas, &view, size);
        self.queue.present(next);
        Ok(())
    }

    /// Draws one frame and reads it back as a picture the size of the canvas.
    pub fn capture(&mut self, world: Option<&World>, canvas: &Canvas) -> Result<Canvas, String> {
        let (w, h) = (canvas.w as u32, canvas.h as u32);
        let target = picture(
            &self.device,
            (w, h, 1),
            FLAT,
            1,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        );
        self.draw(
            world,
            canvas,
            &target.create_view(&Default::default()),
            (w, h),
        );
        let stride = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(stride * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut commands = self.device.create_command_encoder(&Default::default());
        commands.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            target.size(),
        );
        self.queue.submit([commands.finish()]);
        let (tell, told) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            // The receiver only goes away if this function already failed.
            let _ = tell.send(r);
        });
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .map_err(|e| format!("the graphics card did not finish: {e}"))?;
        told.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("cannot read the picture back: {e}"))?;
        let bytes = buffer
            .get_mapped_range(..)
            .map_err(|e| format!("cannot read the picture back: {e:?}"))?;
        let mut out = Canvas::new(canvas.w, canvas.h);
        for (row, line) in out
            .px
            .chunks_mut(canvas.w)
            .zip(bytes.chunks(stride as usize))
        {
            for (p, c) in row.iter_mut().zip(line.as_chunks::<4>().0) {
                *p = rgb(c[0], c[1], c[2]);
            }
        }
        Ok(out)
    }
}

/// Starts a pass that clears whatever it draws to.
fn begin<'a>(
    commands: &'a mut wgpu::CommandEncoder,
    color: Option<&wgpu::TextureView>,
    depth: Option<&wgpu::TextureView>,
) -> wgpu::RenderPass<'a> {
    let color = color.map(|view| wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            store: wgpu::StoreOp::Store,
        },
    });
    let colors = [color];
    commands.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: if colors[0].is_some() { &colors } else { &[] },
        depth_stencil_attachment: depth.map(|view| wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
