// Three points make a triangle. Two make a very thin lawsuit.
//! Normalized mesh — ORKB `norm.mesh`.
//!
//! CI fixtures must use [`Mesh::complex_prop_assembly`] (or similar), **not**
//! quads/cubes. [`Mesh::is_simple_geometry`] is the gate used by builders/tests.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};

/// Thresholds below which a mesh is treated as "simple geometry" (forbidden for
/// shipped ORAF / demo fixtures). Quads, cubes, and tiny planar props fail this.
pub const SIMPLE_GEOM_MAX_VERTICES: usize = 48;
pub const SIMPLE_GEOM_MAX_TRIANGLES: usize = 64;
pub const SIMPLE_GEOM_MAX_SUBMESHES: usize = 1;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable, Serialize, Deserialize)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub tangent: [f32; 4],
}

impl Vertex {
    pub fn pos(x: f32, y: f32, z: f32) -> Self {
        Self {
            position: [x, y, z],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            color: [1.0, 1.0, 1.0, 1.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubMesh {
    pub name: String,
    pub material_index: usize,
    pub index_start: u32,
    pub index_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Mesh {
    pub name: String,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub submeshes: Vec<SubMesh>,
    /// ORKB ids documenting provenance.
    pub orkb_ids: Vec<String>,
}

/// Axis-aligned bounds in mesh local space.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Aabb {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Aabb {
    pub fn center(self) -> [f32; 3] {
        [
            (self.min[0] + self.max[0]) * 0.5,
            (self.min[1] + self.max[1]) * 0.5,
            (self.min[2] + self.max[2]) * 0.5,
        ]
    }

    pub fn extent(self) -> [f32; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }

    pub fn radius(self) -> f32 {
        let e = self.extent();
        0.5 * (e[0] * e[0] + e[1] * e[1] + e[2] * e[2]).sqrt()
    }
}

impl Mesh {
    /// True for quads, cubes, and other tiny planar/box props. Fixture builders
    /// must reject these — use [`Self::complex_prop_assembly`] instead.
    pub fn is_simple_geometry(&self) -> bool {
        let tris = self.indices.len() / 3;
        self.vertices.len() <= SIMPLE_GEOM_MAX_VERTICES
            || tris <= SIMPLE_GEOM_MAX_TRIANGLES
            || self.submeshes.len() <= SIMPLE_GEOM_MAX_SUBMESHES
                && self.vertices.len() <= SIMPLE_GEOM_MAX_VERTICES * 2
                && tris <= SIMPLE_GEOM_MAX_TRIANGLES * 2
                && self.is_mostly_axis_aligned_boxlike()
    }

    fn is_mostly_axis_aligned_boxlike(&self) -> bool {
        if self.vertices.len() > 32 {
            return false;
        }
        // Few unique normals → box/plane, not a curved assembly.
        let mut normals: Vec<[i32; 3]> = Vec::new();
        for v in &self.vertices {
            let q = [
                (v.normal[0] * 4.0).round() as i32,
                (v.normal[1] * 4.0).round() as i32,
                (v.normal[2] * 4.0).round() as i32,
            ];
            if !normals.iter().any(|n| *n == q) {
                normals.push(q);
            }
        }
        normals.len() <= 6
    }

    /// Panic if this mesh is simple geometry (CI / fixture invariant).
    pub fn assert_not_simple_geometry(&self) {
        assert!(
            !self.is_simple_geometry(),
            "mesh '{}' is simple geometry (verts={} tris={} submeshes={}) — fixtures must use complex_prop_assembly",
            self.name,
            self.vertices.len(),
            self.indices.len() / 3,
            self.submeshes.len()
        );
    }

    /// Unit-test-only planar quad. **Not** a shipped fixture mesh.
    pub fn textured_quad() -> Self {
        let v = |x, y, z, u, v| {
            let mut vert = Vertex::pos(x, y, z);
            vert.uv = [u, v];
            vert
        };
        Self {
            name: "quad_unit_test_only".into(),
            vertices: vec![
                v(-1.0, -1.0, 0.0, 0.0, 1.0),
                v(1.0, -1.0, 0.0, 1.0, 1.0),
                v(1.0, 1.0, 0.0, 1.0, 0.0),
                v(-1.0, 1.0, 0.0, 0.0, 0.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            submeshes: vec![SubMesh {
                name: "main".into(),
                material_index: 0,
                index_start: 0,
                index_count: 6,
            }],
            orkb_ids: vec!["norm.mesh".into()],
        }
    }

    /// UV torus (major × minor rings). Curved surface with varying normals.
    pub fn uv_torus(major_seg: u32, minor_seg: u32, r_major: f32, r_minor: f32) -> Self {
        let major_seg = major_seg.max(8);
        let minor_seg = minor_seg.max(6);
        let mut vertices = Vec::with_capacity((major_seg * minor_seg) as usize);
        for i in 0..major_seg {
            let u = i as f32 / major_seg as f32;
            let theta = u * std::f32::consts::TAU;
            let ct = theta.cos();
            let st = theta.sin();
            for j in 0..minor_seg {
                let v = j as f32 / minor_seg as f32;
                let phi = v * std::f32::consts::TAU;
                let cp = phi.cos();
                let sp = phi.sin();
                let x = (r_major + r_minor * cp) * ct;
                let y = r_minor * sp;
                let z = (r_major + r_minor * cp) * st;
                let nx = cp * ct;
                let ny = sp;
                let nz = cp * st;
                let mut vert = Vertex::pos(x, y, z);
                vert.normal = [nx, ny, nz];
                vert.uv = [u, v];
                // Hue along the ring so vertex colours vary.
                vert.color = [
                    0.35 + 0.65 * u,
                    0.25 + 0.55 * v,
                    0.55 + 0.45 * (1.0 - u),
                    1.0,
                ];
                let tx = -st;
                let tz = ct;
                vert.tangent = [tx, 0.0, tz, 1.0];
                vertices.push(vert);
            }
        }
        let mut indices = Vec::new();
        for i in 0..major_seg {
            let i0 = i * minor_seg;
            let i1 = ((i + 1) % major_seg) * minor_seg;
            for j in 0..minor_seg {
                let j1 = (j + 1) % minor_seg;
                let a = i0 + j;
                let b = i1 + j;
                let c = i1 + j1;
                let d = i0 + j1;
                indices.extend_from_slice(&[a, b, c, a, c, d]);
            }
        }
        let index_count = indices.len() as u32;
        Self {
            name: "uv_torus".into(),
            vertices,
            indices,
            submeshes: vec![SubMesh {
                name: "torus_body".into(),
                material_index: 0,
                index_start: 0,
                index_count,
            }],
            orkb_ids: vec!["norm.mesh".into()],
        }
    }

    /// UV sphere (stacks × slices).
    pub fn uv_sphere(stacks: u32, slices: u32, radius: f32) -> Self {
        let stacks = stacks.max(4);
        let slices = slices.max(6);
        let mut vertices = Vec::new();
        for i in 0..=stacks {
            let v = i as f32 / stacks as f32;
            let phi = v * std::f32::consts::PI;
            let sp = phi.sin();
            let cp = phi.cos();
            for j in 0..=slices {
                let u = j as f32 / slices as f32;
                let theta = u * std::f32::consts::TAU;
                let ct = theta.cos();
                let st = theta.sin();
                let nx = sp * ct;
                let ny = cp;
                let nz = sp * st;
                let mut vert = Vertex::pos(nx * radius, ny * radius, nz * radius);
                vert.normal = [nx, ny, nz];
                vert.uv = [u, v];
                vert.color = [0.4 + 0.6 * u, 0.5 + 0.4 * v, 0.7, 1.0];
                vert.tangent = [-st, 0.0, ct, 1.0];
                vertices.push(vert);
            }
        }
        let stride = slices + 1;
        let mut indices = Vec::new();
        for i in 0..stacks {
            for j in 0..slices {
                let a = i * stride + j;
                let b = a + stride;
                indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
        let index_count = indices.len() as u32;
        Self {
            name: "uv_sphere".into(),
            vertices,
            indices,
            submeshes: vec![SubMesh {
                name: "sphere_shell".into(),
                material_index: 0,
                index_start: 0,
                index_count,
            }],
            orkb_ids: vec!["norm.mesh".into()],
        }
    }

    /// Multi-part synthetic prop: torus ring + offset sphere + twisted ribbon.
    /// Explicitly **not** simple geometry — default for ORAF / viewer fixtures.
    pub fn complex_prop_assembly() -> Self {
        let torus = Self::uv_torus(28, 14, 1.15, 0.32);
        let mut sphere = Self::uv_sphere(12, 20, 0.45);
        for v in &mut sphere.vertices {
            v.position[0] += 1.55;
            v.position[1] += 0.35;
            v.color = [
                v.color[0] * 0.7,
                0.85,
                v.color[2] * 0.5 + 0.4,
                1.0,
            ];
        }
        let ribbon = Self::twisted_ribbon(48, 6, 2.4, 0.18);

        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let mut submeshes = Vec::new();

        let mut append = |src: &Mesh, mat: usize, name: &str| {
            let base = vertices.len() as u32;
            let index_start = indices.len() as u32;
            vertices.extend_from_slice(&src.vertices);
            indices.extend(src.indices.iter().map(|i| i + base));
            submeshes.push(SubMesh {
                name: name.into(),
                material_index: mat,
                index_start,
                index_count: src.indices.len() as u32,
            });
        };

        append(&torus, 0, "ring");
        append(&sphere, 1, "knob");
        append(&ribbon, 0, "ribbon");

        let mesh = Self {
            name: "complex_prop_assembly".into(),
            vertices,
            indices,
            submeshes,
            orkb_ids: vec!["norm.mesh".into()],
        };
        mesh.assert_not_simple_geometry();
        mesh
    }

    /// Helical ribbon strip (non-planar, multi-segment).
    pub fn twisted_ribbon(segments: u32, width_seg: u32, length: f32, width: f32) -> Self {
        let segments = segments.max(8);
        let width_seg = width_seg.max(2);
        let mut vertices = Vec::new();
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            let angle = t * std::f32::consts::TAU * 2.5;
            let cx = (t - 0.5) * length;
            let cy = (angle * 0.35).sin() * 0.55;
            let cz = (angle * 0.35).cos() * 0.55;
            let twist = angle * 0.5;
            let bx = twist.cos();
            let by = twist.sin();
            for j in 0..=width_seg {
                let s = j as f32 / width_seg as f32 - 0.5;
                let ox = 0.0;
                let oy = bx * s * width;
                let oz = by * s * width;
                let mut vert = Vertex::pos(cx + ox, cy + oy, cz + oz);
                let nx = 0.0;
                let ny = -by;
                let nz = bx;
                let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
                vert.normal = [nx / len, ny / len, nz / len];
                vert.uv = [t, s + 0.5];
                vert.color = [0.9, 0.45 + 0.4 * t, 0.2 + 0.3 * (s + 0.5), 1.0];
                vert.tangent = [1.0, 0.0, 0.0, 1.0];
                vertices.push(vert);
            }
        }
        let stride = width_seg + 1;
        let mut indices = Vec::new();
        for i in 0..segments {
            for j in 0..width_seg {
                let a = i * stride + j;
                let b = a + stride;
                indices.extend_from_slice(&[a, b, a + 1, b, b + 1, a + 1]);
            }
        }
        let index_count = indices.len() as u32;
        Self {
            name: "twisted_ribbon".into(),
            vertices,
            indices,
            submeshes: vec![SubMesh {
                name: "ribbon".into(),
                material_index: 0,
                index_start: 0,
                index_count,
            }],
            orkb_ids: vec!["norm.mesh".into()],
        }
    }

    pub fn aabb(&self) -> Option<Aabb> {
        let mut it = self.vertices.iter();
        let first = it.next()?;
        let mut min = first.position;
        let mut max = first.position;
        for v in it {
            for i in 0..3 {
                min[i] = min[i].min(v.position[i]);
                max[i] = max[i].max(v.position[i]);
            }
        }
        Some(Aabb { min, max })
    }

    /// Append `src` vertices/indices as a new submesh (material index remapped by `mat`).
    pub fn append_submesh(&mut self, src: &Mesh, material_index: usize, name: &str) {
        let base = self.vertices.len() as u32;
        let index_start = self.indices.len() as u32;
        self.vertices.extend_from_slice(&src.vertices);
        self.indices.extend(src.indices.iter().map(|i| i + base));
        self.submeshes.push(SubMesh {
            name: name.into(),
            material_index,
            index_start,
            index_count: src.indices.len() as u32,
        });
    }

    /// Apply translation / quaternion (xyzw) / non-uniform scale in place.
    /// Normals and tangents are rotated (not re-orthonormalized beyond normalize).
    pub fn apply_trs(&mut self, translation: [f32; 3], rotation_xyzw: [f32; 4], scale: [f32; 3]) {
        for v in &mut self.vertices {
            let p = scale3(v.position, scale);
            let p = quat_rotate(rotation_xyzw, p);
            v.position = [
                p[0] + translation[0],
                p[1] + translation[1],
                p[2] + translation[2],
            ];
            v.normal = normalize3(quat_rotate(rotation_xyzw, v.normal));
            let t = quat_rotate(rotation_xyzw, [v.tangent[0], v.tangent[1], v.tangent[2]]);
            let t = normalize3(t);
            v.tangent = [t[0], t[1], t[2], v.tangent[3]];
        }
    }

    /// Clone, transform, and return (leaves `self` unchanged).
    pub fn transformed(
        &self,
        translation: [f32; 3],
        rotation_xyzw: [f32; 4],
        scale: [f32; 3],
    ) -> Self {
        let mut m = self.clone();
        m.apply_trs(translation, rotation_xyzw, scale);
        m
    }
}

fn scale3(v: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    [v[0] * s[0], v[1] * s[1], v[2] * s[2]]
}

fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-8);
    [v[0] / len, v[1] / len, v[2] / len]
}

/// Rotate vector by unit quaternion stored as xyzw.
fn quat_rotate(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let (qx, qy, qz, qw) = (q[0], q[1], q[2], q[3]);
    let (vx, vy, vz) = (v[0], v[1], v[2]);
    // t = 2 * cross(q.xyz, v)
    let tx = 2.0 * (qy * vz - qz * vy);
    let ty = 2.0 * (qz * vx - qx * vz);
    let tz = 2.0 * (qx * vy - qy * vx);
    // v + qw * t + cross(q.xyz, t)
    [
        vx + qw * tx + (qy * tz - qz * ty),
        vy + qw * ty + (qz * tx - qx * tz),
        vz + qw * tz + (qx * ty - qy * tx),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quad_and_legacy_shapes_are_simple() {
        assert!(Mesh::textured_quad().is_simple_geometry());
    }

    #[test]
    fn complex_prop_is_not_simple() {
        let m = Mesh::complex_prop_assembly();
        assert!(!m.is_simple_geometry());
        assert!(m.vertices.len() > SIMPLE_GEOM_MAX_VERTICES);
        assert!(m.indices.len() / 3 > SIMPLE_GEOM_MAX_TRIANGLES);
        assert!(m.submeshes.len() >= 3);
    }

    #[test]
    fn apply_trs_translates_and_scales() {
        let mut m = Mesh::uv_sphere(8, 12, 1.0);
        let before = m.vertices[0].position;
        m.apply_trs([10.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], [2.0, 2.0, 2.0]);
        assert!((m.vertices[0].position[0] - (before[0] * 2.0 + 10.0)).abs() < 1e-4);
    }
}
