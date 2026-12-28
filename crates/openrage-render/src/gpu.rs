// A moment of silence for the fan bearing about to give its life.
use crate::camera::Camera;
use crate::pass::DrawMode;
use crate::shadow::Shadow;
use bytemuck::{Pod, Zeroable};
use openrage_assets::{FixtureScene, Mesh, TextureImage, Vertex};
use wgpu::util::DeviceExt;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error("wgpu: {0}")]
    Wgpu(String),
    #[error(transparent)]
    Asset(#[from] openrage_assets::AssetError),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, RenderError>;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    view_proj: [[f32; 4]; 4],
    light_dir: [f32; 4],
    ambient: [f32; 4],
    sun: [[f32; 4]; 4],
    eye: [f32; 4],
}

/// One endpoint of an overlay line (model space, linear RGBA).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, PartialEq)]
pub struct OverlayVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

#[derive(Debug, Default, Clone)]
pub struct RendererStats {
    pub vertices: u32,
    pub indices: u32,
    pub textures: u32,
    pub gpu_bytes_est: u64,
    pub frames: u64,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    shadow: Option<Shadow>,
    bind_group_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    pub camera: Camera,
    pub draw_mode: DrawMode,
    pub stats: RendererStats,
    mesh_vb: Option<wgpu::Buffer>,
    mesh_ib: Option<wgpu::Buffer>,
    index_count: u32,
    bind_group: Option<wgpu::BindGroup>,
    uniform_buf: wgpu::Buffer,
    color_format: wgpu::TextureFormat,
    light: [f32; 4],
    samples: u32,
    msaa: Option<wgpu::TextureView>,
    depth_format: wgpu::TextureFormat,
    depth_tex: Option<(wgpu::Texture, u32, u32)>,
    overlay_pipeline: wgpu::RenderPipeline,
    overlay_bind_group: wgpu::BindGroup,
    overlay_vb: Option<wgpu::Buffer>,
    overlay_vertex_count: u32,
}

impl Renderer {
    pub fn new_headless() -> Result<Self> {
        Self::headless_with_msaa(false)
    }
    pub fn headless_with_msaa(enabled: bool) -> Result<Self> {
        Self::headless(enabled, false)
    }
    pub fn headless_street() -> Result<Self> {
        Self::headless(true, true)
    }
    fn headless(enabled: bool, street: bool) -> Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: true,
        }))
        .ok_or_else(|| RenderError::Wgpu("no suitable wgpu adapter".into()))?;

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("openrage"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .map_err(|e| RenderError::Wgpu(format!("device: {e}")))?;

        Self::configured(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            enabled,
            street,
        )
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Direction of incident light in the world coordinate frame.
    pub fn set_light_direction(&mut self, direction: [f32; 3]) {
        let [x, y, z] = direction;
        if x.hypot(y).hypot(z).is_finite() && x.hypot(y).hypot(z) > 1e-5 {
            self.light = [x, y, z, 0.];
        }
    }
    pub fn color_format(&self) -> wgpu::TextureFormat {
        self.color_format
    }

    pub fn from_device(
        device: wgpu::Device,
        queue: wgpu::Queue,
        color_format: wgpu::TextureFormat,
    ) -> Result<Self> {
        Self::device_with_msaa(device, queue, color_format, false)
    }
    pub fn device_with_msaa(
        device: wgpu::Device,
        queue: wgpu::Queue,
        color_format: wgpu::TextureFormat,
        enabled: bool,
    ) -> Result<Self> {
        Self::configured(device, queue, color_format, enabled, false)
    }
    pub fn street(
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Result<Self> {
        Self::configured(device, queue, format, true, true)
    }
    fn configured(
        device: wgpu::Device,
        queue: wgpu::Queue,
        color_format: wgpu::TextureFormat,
        enabled: bool,
        street: bool,
    ) -> Result<Self> {
        let samples = if enabled
            && matches!(
                color_format,
                wgpu::TextureFormat::Rgba8UnormSrgb
                    | wgpu::TextureFormat::Bgra8UnormSrgb
                    | wgpu::TextureFormat::Bgra8Unorm
                    | wgpu::TextureFormat::Rgba8Unorm
            ) {
            4
        } else {
            1
        };
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("openrage-lit"),
            source: wgpu::ShaderSource::Wgsl(
                format!("{}\n{}", SHADER, include_str!("street.wgsl")).into(),
            ),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("orkb-sys.render"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let shadow_layout = street.then(|| Shadow::layout(&device));
        let mut layouts = vec![&bind_group_layout];
        if let Some(layout) = &shadow_layout {
            layouts.push(layout);
        }
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("openrage-pl"),
            bind_group_layouts: &layouts,
            push_constant_ranges: &[],
        });

        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3,
                1 => Float32x3,
                2 => Float32x2,
                3 => Float32x4,
                4 => Float32x4
            ],
        };

        let depth_format = wgpu::TextureFormat::Depth32Float;
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("openrage-rp"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: std::slice::from_ref(&vertex_layout),
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if street { "fs_street" } else { "fs_main" }),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });

        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let overlay_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let overlay_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &overlay_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("openrage-overlay"),
            source: wgpu::ShaderSource::Wgsl(OVERLAY_SHADER.into()),
        });
        let overlay_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[&overlay_layout],
            push_constant_ranges: &[],
        });
        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&overlay_pl),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<OverlayVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: color_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                ..Default::default()
            },
            // Drawn over the mesh: bones stay visible inside the surface.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            multiview: None,
            cache: None,
        });

        let shadow = shadow_layout
            .map(|layout| Shadow::new(&device, &layout, &overlay_layout, &shader, &vertex_layout));
        let mut camera = Camera::default();
        camera.sync_orbit_eye();

        Ok(Self {
            device,
            queue,
            pipeline,
            shadow,
            bind_group_layout,
            sampler,
            camera,
            draw_mode: DrawMode::Shaded,
            stats: RendererStats::default(),
            mesh_vb: None,
            mesh_ib: None,
            index_count: 0,
            bind_group: None,
            uniform_buf,
            color_format,
            depth_format,
            light: [-0.4, -1., -0.3, 0.],
            samples,
            msaa: None,
            depth_tex: None,
            overlay_pipeline,
            overlay_bind_group,
            overlay_vb: None,
            overlay_vertex_count: 0,
        })
    }

    /// Replace the overlay line list (pairs of vertices). An empty slice clears it.
    pub fn set_overlay_lines(&mut self, vertices: &[OverlayVertex]) -> Result<()> {
        if vertices.len() % 2 != 0 {
            return Err(RenderError::Message(format!(
                "overlay line list needs an even vertex count, got {}",
                vertices.len()
            )));
        }
        if vertices.is_empty() {
            self.overlay_vb = None;
            self.overlay_vertex_count = 0;
            return Ok(());
        }
        self.overlay_vb = Some(
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("overlay-vb"),
                    contents: bytemuck::cast_slice(vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
        );
        self.overlay_vertex_count = vertices.len() as u32;
        Ok(())
    }

    /// Compute skinner that shares this renderer's device and queue (viewer draw path).
    pub fn gpu_skinner(&self) -> crate::skin::GpuSkinner {
        crate::skin::GpuSkinner::from_device(self.device.clone(), self.queue.clone())
    }

    fn depth_view(&mut self, width: u32, height: u32) -> wgpu::TextureView {
        let need_new = match &self.depth_tex {
            Some((_, w, h)) => *w != width || *h != height,
            None => true,
        };
        if need_new {
            let depth = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("depth"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: self.samples,
                dimension: wgpu::TextureDimension::D2,
                format: self.depth_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            // Color and depth retire together on resize. Mismatched samples upset the coroner.
            if self.samples > 1 {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("multisampled color"),
                    size: depth.size(),
                    mip_level_count: 1,
                    sample_count: self.samples,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.color_format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                self.msaa = Some(texture.create_view(&Default::default()));
            }
            self.depth_tex = Some((depth, width, height));
        }
        self.depth_tex
            .as_ref()
            .unwrap()
            .0
            .create_view(&Default::default())
    }

    /// Draw the loaded scene into an existing color target (window surface or offscreen).
    pub fn draw_frame(
        &mut self,
        color_view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Result<()> {
        if self.mesh_vb.is_none() || self.mesh_ib.is_none() {
            return Err(RenderError::Message("no mesh loaded".into()));
        }
        if self.bind_group.is_none() {
            return Err(RenderError::Message("no texture bound".into()));
        }

        let aspect = width as f32 / height.max(1) as f32;
        let vp = self.camera.view_proj(aspect);
        let uniforms = Uniforms {
            view_proj: vp.to_cols_array_2d(),
            light_dir: self.light,
            ambient: [0.25, 0.25, 0.28, 1.0],
            sun: Shadow::matrix(self.camera.target, self.light).to_cols_array_2d(),
            eye: self.camera.eye.extend(1.).to_array(),
        };
        self.queue
            .write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&uniforms));

        let depth_view = self.depth_view(width, height);
        let index_count = self.index_count;
        let overlay_count = self.overlay_vertex_count;
        let draw_mesh = self.draw_mode != DrawMode::Bounds;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("enc") });
        if let Some(shadow) = &self.shadow {
            shadow.draw(
                &mut encoder,
                &self.overlay_bind_group,
                self.mesh_vb.as_ref().unwrap(),
                self.mesh_ib.as_ref().unwrap(),
                index_count,
            );
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: self.msaa.as_ref().unwrap_or(color_view),
                    resolve_target: self.msaa.as_ref().map(|_| color_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.08,
                            g: 0.09,
                            b: 0.12,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            if let Some(shadow) = &self.shadow {
                pass.set_bind_group(1, &shadow.group, &[]);
            }
            pass.set_bind_group(0, self.bind_group.as_ref().unwrap(), &[]);
            pass.set_vertex_buffer(0, self.mesh_vb.as_ref().unwrap().slice(..));
            pass.set_index_buffer(
                self.mesh_ib.as_ref().unwrap().slice(..),
                wgpu::IndexFormat::Uint32,
            );
            if draw_mesh {
                pass.draw_indexed(0..index_count, 0, 0..1);
            }
            if let Some(ovb) = self.overlay_vb.as_ref() {
                pass.set_pipeline(&self.overlay_pipeline);
                pass.set_bind_group(0, &self.overlay_bind_group, &[]);
                pass.set_vertex_buffer(0, ovb.slice(..));
                pass.draw(0..overlay_count, 0..1);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        self.stats.frames += 1;
        Ok(())
    }

    pub fn load_scene(&mut self, scene: &FixtureScene) -> Result<()> {
        self.upload_mesh(&scene.mesh)?;
        let tex = scene
            .textures
            .first()
            .cloned()
            .unwrap_or_else(|| TextureImage::checker("fallback", 4));
        self.bind_texture(&tex)?;
        Ok(())
    }

    pub fn upload_mesh(&mut self, mesh: &Mesh) -> Result<()> {
        if mesh.vertices.is_empty() || mesh.indices.is_empty() {
            self.stats.vertices = 0;
            self.stats.indices = 0;
            self.stats.gpu_bytes_est = 0;
            self.index_count = 0;
            self.mesh_vb = None;
            self.mesh_ib = None;
            return Ok(());
        }
        if self.shadow.is_some()
            && self.stats.vertices as usize == mesh.vertices.len()
            && self.stats.indices as usize == mesh.indices.len()
        {
            if let (Some(vb), Some(ib)) = (&self.mesh_vb, &self.mesh_ib) {
                self.queue
                    .write_buffer(vb, 0, bytemuck::cast_slice(&mesh.vertices));
                self.queue
                    .write_buffer(ib, 0, bytemuck::cast_slice(&mesh.indices));
                return Ok(());
            }
        }
        let vb = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vb"),
                contents: bytemuck::cast_slice(&mesh.vertices),
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            });
        let ib = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("ib"),
                contents: bytemuck::cast_slice(&mesh.indices),
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            });
        self.stats.vertices = mesh.vertices.len() as u32;
        self.stats.indices = mesh.indices.len() as u32;
        self.stats.gpu_bytes_est =
            (mesh.vertices.len() * std::mem::size_of::<Vertex>() + mesh.indices.len() * 4) as u64;
        self.index_count = mesh.indices.len() as u32;
        self.mesh_vb = Some(vb);
        self.mesh_ib = Some(ib);
        Ok(())
    }

    pub fn bind_texture(&mut self, image: &TextureImage) -> Result<()> {
        image.validate()?;
        let rgba = image.to_rgba8()?;
        let size = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(&image.name),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: if image.srgb {
                wgpu::TextureFormat::Rgba8UnormSrgb
            } else {
                wgpu::TextureFormat::Rgba8Unorm
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * image.width),
                rows_per_image: Some(image.height),
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        self.bind_group = Some(bind_group);
        self.stats.textures = 1;
        self.stats.gpu_bytes_est += rgba.len() as u64;
        // Keep texture alive via Arc in future; for now leak intentionally into GPU.
        std::mem::forget(texture);
        Ok(())
    }

    pub fn render_to_rgba(&mut self, width: u32, height: u32) -> Result<Vec<u8>> {
        let color = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.color_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = color.create_view(&Default::default());
        self.draw_frame(&color_view, width, height)?;

        let unpadded = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded = (unpadded + align - 1) / align * align;
        let buffer_size = (padded * height) as u64;
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            color.size(),
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| RenderError::Wgpu(e.to_string()))?
            .map_err(|e| RenderError::Wgpu(e.to_string()))?;
        let data = slice.get_mapped_range();
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for row in 0..height {
            let start = (row * padded) as usize;
            rgba.extend_from_slice(&data[start..start + unpadded as usize]);
        }
        drop(data);
        readback.unmap();
        Ok(rgba)
    }
}

const SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>,
    ambient: vec4<f32>,
    sun:mat4x4<f32>, eye:vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var t_diffuse: texture_2d<f32>;
@group(0) @binding(2) var s_diffuse: sampler;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
    @location(4) tangent: vec4<f32>,
};
struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) world:vec3<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(v.position, 1.0);
    o.normal = v.normal;
    o.uv = v.uv;
    o.color = v.color;
    o.world=v.position;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    let albedo = textureSample(t_diffuse, s_diffuse, i.uv) * i.color;
    let n = normalize(i.normal);
    let l = normalize(-u.light_dir.xyz);
    let ndotl = max(dot(n, l), 0.0);
    let lit = albedo.rgb * (u.ambient.rgb + ndotl);
    return vec4<f32>(lit, albedo.a);
}
"#;

const OVERLAY_SHADER: &str = r#"
struct Uniforms {
    view_proj: mat4x4<f32>,
    light_dir: vec4<f32>,
    ambient: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(@location(0) position: vec3<f32>, @location(1) color: vec4<f32>) -> VsOut {
    var o: VsOut;
    o.clip = u.view_proj * vec4<f32>(position, 1.0);
    o.color = color;
    return o;
}

@fragment
fn fs_main(i: VsOut) -> @location(0) vec4<f32> {
    return i.color;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_assets::FixtureAsset;

    #[test]
    fn overlay_lines_render_over_mesh() {
        let Ok(mut r) = Renderer::new_headless() else {
            eprintln!("wgpu headless unavailable — skipped");
            return;
        };
        let scene = FixtureAsset::demo_complex_prop().scene;
        r.load_scene(&scene).unwrap();
        let aabb = scene.mesh.aabb().unwrap();
        r.camera.frame_aabb(aabb.min, aabb.max);
        r.camera.sync_orbit_eye();
        let green = [0.0, 1.0, 0.0, 1.0];
        let c = aabb.center();
        let mut lines = Vec::new();
        // Several parallel segments through the centre so at least one covers pixels.
        for dx in [-0.02f32, 0.0, 0.02] {
            lines.push(OverlayVertex {
                position: [c[0] + dx, aabb.min[1], c[2]],
                color: green,
            });
            lines.push(OverlayVertex {
                position: [c[0] + dx, aabb.max[1], c[2]],
                color: green,
            });
        }
        r.set_overlay_lines(&lines).unwrap();
        let rgba = r.render_to_rgba(128, 128).unwrap();
        let pure_green = rgba
            .chunks_exact(4)
            .filter(|p| p[0] < 10 && p[1] > 245 && p[2] < 10)
            .count();
        assert!(pure_green > 20, "overlay pixels found: {pure_green}");

        r.set_overlay_lines(&[]).unwrap();
        let rgba = r.render_to_rgba(128, 128).unwrap();
        assert_eq!(
            rgba.chunks_exact(4)
                .filter(|p| p[0] < 10 && p[1] > 245 && p[2] < 10)
                .count(),
            0
        );
        assert!(r.set_overlay_lines(&lines[..1]).is_err());
    }

    #[test]
    fn headless_smoke() {
        let Ok(mut r) = Renderer::new_headless() else {
            eprintln!("wgpu headless unavailable — skipped");
            return;
        };
        let scene = FixtureAsset::demo_textured_quad().scene;
        r.load_scene(&scene).unwrap();
        let rgba = r.render_to_rgba(64, 64).unwrap();
        assert_eq!(rgba.len(), 64 * 64 * 4);
        // Expect non-clear pixels somewhere
        assert!(rgba.iter().any(|&b| b > 20));
    }
}
