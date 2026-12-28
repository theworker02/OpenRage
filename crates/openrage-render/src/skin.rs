// If the jaw follows the knee, cancel the close-up.
//! GPU linear blend skinning (wgpu compute) — ORKB `beh.skinning-gpu`.
//!
//! Same formula as the CPU reference (`beh.skinning-cpu-reference`): per influence weight
//! `w / 255`, zero weights skipped, positions blended through the skin matrix, normals
//! through its inverse-transpose and then normalised (zero stays zero). Inputs are checked
//! on the CPU before dispatch because a shader cannot report errors.

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::gpu::{RenderError, Result};

const WORKGROUP: u32 = 64;

const SHADER: &str = r#"
struct VertexIn { pos: vec4<f32>, nrm: vec4<f32>, inf: vec4<u32> };
struct Slot { skin: mat4x4<f32>, normal: mat4x4<f32> };
struct VertexOut { pos: vec4<f32>, nrm: vec4<f32> };
struct Params { count: u32, slots: u32, pad0: u32, pad1: u32 };

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> verts: array<VertexIn>;
@group(0) @binding(2) var<storage, read> slots: array<Slot>;
@group(0) @binding(3) var<storage, read_write> out_verts: array<VertexOut>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let v = gid.x;
    if (v >= params.count) { return; }
    let vin = verts[v];
    let p = vec4<f32>(vin.pos.xyz, 1.0);
    let n = vin.nrm.xyz;
    var acc_p = vec3<f32>(0.0);
    var acc_n = vec3<f32>(0.0);
    for (var k = 0u; k < 4u; k = k + 1u) {
        let shift = 8u * k;
        let wb = (vin.inf.y >> shift) & 0xFFu;
        if (wb == 0u) { continue; }
        let slot = (vin.inf.x >> shift) & 0xFFu;
        if (slot >= params.slots) { continue; }
        let w = f32(wb) / 255.0;
        let s = slots[slot];
        acc_p = acc_p + w * (s.skin * p).xyz;
        let nm = mat3x3<f32>(s.normal[0].xyz, s.normal[1].xyz, s.normal[2].xyz);
        acc_n = acc_n + w * (nm * n);
    }
    let len = length(acc_n);
    var out_n = vec3<f32>(0.0);
    if (len > 0.0) { out_n = acc_n / len; }
    out_verts[v] = VertexOut(vec4<f32>(acc_p, 1.0), vec4<f32>(out_n, 0.0));
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VertexIn {
    pos: [f32; 4],
    nrm: [f32; 4],
    inf: [u32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Slot {
    skin: [f32; 16],
    normal: [f32; 16],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct VertexOut {
    pos: [f32; 4],
    nrm: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    count: u32,
    slots: u32,
    pad: [u32; 2],
}

/// Skinned `(positions, normals)`.
pub type SkinnedVertices = (Vec<[f32; 3]>, Vec<[f32; 3]>);

/// Copy skinned positions and normals onto a mesh. UVs, colours and tangents are kept.
/// Lengths must match the mesh vertex count.
pub fn apply_skinned_vertices(
    mesh: &openrage_assets::Mesh,
    positions: &[[f32; 3]],
    normals: &[[f32; 3]],
) -> Result<openrage_assets::Mesh> {
    let n = mesh.vertices.len();
    if positions.len() != n || normals.len() != n {
        return Err(RenderError::Message(format!(
            "apply_skinned_vertices: mesh has {n} verts, got {} positions and {} normals",
            positions.len(),
            normals.len()
        )));
    }
    let mut out = mesh.clone();
    for (i, v) in out.vertices.iter_mut().enumerate() {
        v.position = positions[i];
        v.normal = normals[i];
    }
    if !out.orkb_ids.iter().any(|id| id == "beh.skinning-gpu") {
        out.orkb_ids.push("beh.skinning-gpu".into());
    }
    Ok(out)
}

/// Inputs for one skinning dispatch. Matrices are column-major (glam `to_cols_array`).
pub struct GpuSkinInput<'a> {
    pub positions: &'a [[f32; 3]],
    pub normals: &'a [[f32; 3]],
    pub indices: &'a [[u8; 4]],
    pub weights: &'a [[u8; 4]],
    pub skin: &'a [[f32; 16]],
    /// Inverse-transpose of each skin matrix's upper 3×3, column-major.
    pub normal: &'a [[f32; 9]],
}

pub struct GpuSkinner {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    adapter: Option<String>,
}

impl GpuSkinner {
    /// Headless device on any available adapter (fallback adapters allowed).
    pub fn new_headless() -> Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .or_else(|| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
        })
        .ok_or_else(|| RenderError::Wgpu("no suitable wgpu adapter".into()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("openrage-skin"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::downlevel_defaults(),
                memory_hints: Default::default(),
            },
            None,
        ))
        .map_err(|e| RenderError::Wgpu(format!("device: {e}")))?;
        let info = adapter.get_info();
        let mut s = Self::from_device(device, queue);
        s.adapter = Some(format!(
            "{} ({:?}, {:?})",
            info.name, info.backend, info.device_type
        ));
        Ok(s)
    }

    /// Adapter description when created by [`GpuSkinner::new_headless`].
    pub fn adapter(&self) -> Option<&str> {
        self.adapter.as_deref()
    }

    pub fn from_device(device: wgpu::Device, queue: wgpu::Queue) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("orkb-beh.skinning-gpu"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("skin"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(1, true),
                storage(2, true),
                storage(3, false),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("skin"),
            bind_group_layouts: &[&layout],
            push_constant_ranges: &[],
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("skin"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self {
            device,
            queue,
            pipeline,
            layout,
            adapter: None,
        }
    }

    /// Skin on the GPU and read the result back. Returns (positions, normals).
    pub fn skin(&self, input: &GpuSkinInput<'_>) -> Result<SkinnedVertices> {
        let n = input.positions.len();
        if input.normals.len() != n || input.indices.len() != n || input.weights.len() != n {
            return Err(RenderError::Message(format!(
                "skin: {n} positions, {} normals, {} indices, {} weights",
                input.normals.len(),
                input.indices.len(),
                input.weights.len()
            )));
        }
        if input.normal.len() != input.skin.len() {
            return Err(RenderError::Message(format!(
                "skin: {} skin matrices but {} normal matrices",
                input.skin.len(),
                input.normal.len()
            )));
        }
        let slots = input.skin.len();
        for (v, (idx, w)) in input.indices.iter().zip(input.weights).enumerate() {
            for k in 0..4 {
                if w[k] != 0 && usize::from(idx[k]) >= slots {
                    return Err(RenderError::Message(format!(
                        "skin: vertex {v} slot {} outside palette of {slots}",
                        idx[k]
                    )));
                }
            }
        }
        if n == 0 {
            return Ok((Vec::new(), Vec::new()));
        }

        let verts: Vec<VertexIn> = (0..n)
            .map(|v| {
                let p = input.positions[v];
                let nr = input.normals[v];
                VertexIn {
                    pos: [p[0], p[1], p[2], 1.0],
                    nrm: [nr[0], nr[1], nr[2], 0.0],
                    inf: [
                        u32::from_le_bytes(input.indices[v]),
                        u32::from_le_bytes(input.weights[v]),
                        0,
                        0,
                    ],
                }
            })
            .collect();
        let mut slot_data: Vec<Slot> = input
            .skin
            .iter()
            .zip(input.normal)
            .map(|(s, m)| Slot {
                skin: *s,
                normal: [
                    m[0], m[1], m[2], 0.0, m[3], m[4], m[5], 0.0, m[6], m[7], m[8], 0.0, 0.0, 0.0,
                    0.0, 1.0,
                ],
            })
            .collect();
        if slot_data.is_empty() {
            // Storage bindings cannot be zero-sized; every weight is zero in this case.
            slot_data.push(Slot::zeroed());
        }
        let params = Params {
            count: n as u32,
            slots: slots as u32,
            pad: [0; 2],
        };

        let d = &self.device;
        let params_buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin-params"),
            contents: bytemuck::bytes_of(&params),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let verts_buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin-verts"),
            contents: bytemuck::cast_slice(&verts),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let slots_buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("skin-slots"),
            contents: bytemuck::cast_slice(&slot_data),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let out_size = (n * std::mem::size_of::<VertexOut>()) as u64;
        let out_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skin-out"),
            size: out_size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("skin-read"),
            size: out_size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("skin"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: verts_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: slots_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        let mut enc = d.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("skin"),
        });
        {
            let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("skin"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.dispatch_workgroups((n as u32).div_ceil(WORKGROUP), 1, 1);
        }
        enc.copy_buffer_to_buffer(&out_buf, 0, &read_buf, 0, out_size);
        self.queue.submit(Some(enc.finish()));

        let slice = read_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        d.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| RenderError::Wgpu(format!("map channel: {e}")))?
            .map_err(|e| RenderError::Wgpu(format!("map: {e}")))?;
        let out: Vec<VertexOut> = bytemuck::cast_slice(&slice.get_mapped_range()).to_vec();
        read_buf.unmap();

        Ok((
            out.iter().map(|o| [o.pos[0], o.pos[1], o.pos[2]]).collect(),
            out.iter().map(|o| [o.nrm[0], o.nrm[1], o.nrm[2]]).collect(),
        ))
    }
}
