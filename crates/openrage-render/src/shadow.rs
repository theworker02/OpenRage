//! Camera-centred directional shadow map for the native street scene.
use glam::{Mat4, Vec3};
use wgpu::*;

pub(super) struct Shadow {
    pub group: BindGroup,
    depth: TextureView,
    pipeline: RenderPipeline,
}
impl Shadow {
    pub fn layout(device: &Device) -> BindGroupLayout {
        device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("street shadows"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Depth,
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    ty: BindingType::Sampler(SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        })
    }
    pub fn new(
        device: &Device,
        layout: &BindGroupLayout,
        uniforms: &BindGroupLayout,
        shader: &ShaderModule,
        vertices: &VertexBufferLayout,
    ) -> Self {
        let depth = device
            .create_texture(&TextureDescriptor {
                label: Some("street light depth"),
                size: Extent3d {
                    width: 2048,
                    height: 2048,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Depth32Float,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let sampler = device.create_sampler(&SamplerDescriptor {
            compare: Some(CompareFunction::LessEqual),
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("sunlight"),
            layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&depth),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
            ],
        });
        let pl = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("sun camera"),
            bind_group_layouts: &[uniforms],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("shadow caster"),
            layout: Some(&pl),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_depth"),
                buffers: std::slice::from_ref(vertices),
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive: PrimitiveState::default(),
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: DepthBiasState {
                    constant: 2,
                    slope_scale: 1.6,
                    clamp: 0.,
                },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        Self {
            group,
            depth,
            pipeline,
        }
    }
    pub fn matrix(center: Vec3, light: [f32; 4]) -> Mat4 {
        let dir = Vec3::new(light[0], light[1], light[2]).normalize();
        let up = if dir.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z };
        let view = Mat4::look_at_rh(center - dir * 110., center, up);
        let projection = Mat4::orthographic_rh(-42., 42., -42., 42., 0.1, 220.);
        // Snap to whole texels. The lampposts have enough problems without a caffeine habit.
        let vp = projection * view;
        let origin = vp.transform_point3(Vec3::ZERO) * 1024.;
        let offset = (origin.round() - origin) / 1024.;
        Mat4::from_translation(Vec3::new(offset.x, offset.y, 0.)) * vp
    }
    pub fn draw(
        &self,
        encoder: &mut CommandEncoder,
        uniforms: &BindGroup,
        vb: &Buffer,
        ib: &Buffer,
        count: u32,
    ) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("shadow depth"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, uniforms, &[]);
        pass.set_vertex_buffer(0, vb.slice(..));
        pass.set_index_buffer(ib.slice(..), IndexFormat::Uint32);
        pass.draw_indexed(0..count, 0, 0..1);
    }
}
