// Export the skeleton too. Nobody wants to unpack a bag of skin.
//! Minimal glTF 2.0 / GLB writer for OpenRage normalized assets.

use crate::error::{InteropError, Result};
use openrage_animation::IndependentClip;
use openrage_assets::{Material, Mesh, ParsedSkeleton, SkinStreams, TextureImage};
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::Path;

/// Export knobs. Defaults match Unreal / Unity / Blender expectations.
#[derive(Debug, Clone)]
pub struct GltfExportOptions {
    /// Insert a root node that maps Z-up (Rage/OpenRage) → Y-up (glTF).
    pub y_up: bool,
    /// Embed diffuse textures as PNG images in the GLB.
    pub embed_textures: bool,
}

impl Default for GltfExportOptions {
    fn default() -> Self {
        Self {
            y_up: true,
            embed_textures: true,
        }
    }
}

/// One scene to pack into a `.glb`.
pub struct GltfExportRequest<'a> {
    pub name: &'a str,
    pub mesh: &'a Mesh,
    pub materials: &'a [Material],
    pub textures: &'a [TextureImage],
    pub skeleton: Option<&'a ParsedSkeleton>,
    /// Per-vertex blend streams; required together with `bone_palette` for a skin.
    pub skin: Option<&'a SkinStreams>,
    /// Geometry bone palette: slot → skeleton bone index.
    pub bone_palette: Option<&'a [u16]>,
    /// OpenRage-authored clips (not retail YCD decode).
    pub clips: &'a [IndependentClip],
    pub options: GltfExportOptions,
}

struct BinBuilder {
    bin: Vec<u8>,
    accessors: Vec<Value>,
    buffer_views: Vec<Value>,
}

impl BinBuilder {
    fn new() -> Self {
        Self {
            bin: Vec::new(),
            accessors: Vec::new(),
            buffer_views: Vec::new(),
        }
    }

    fn align(&mut self) {
        let n = align4(self.bin.len());
        self.bin.resize(n, 0);
    }

    fn push_f32(
        &mut self,
        data: &[f32],
        typ: &str,
        comps: usize,
        min: Option<Value>,
        max: Option<Value>,
    ) -> usize {
        self.align();
        let byte_offset = self.bin.len();
        for v in data {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let view = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": data.len() * 4,
        }));
        let mut acc = json!({
            "bufferView": view,
            "componentType": 5126,
            "count": data.len() / comps,
            "type": typ,
        });
        if let (Some(mn), Some(mx)) = (min, max) {
            acc["min"] = mn;
            acc["max"] = mx;
        }
        let idx = self.accessors.len();
        self.accessors.push(acc);
        idx
    }

    fn push_indices_u16(&mut self, data: &[u16]) -> usize {
        self.align();
        let byte_offset = self.bin.len();
        for v in data {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let view = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": data.len() * 2,
            "target": 34963
        }));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": 5123,
            "count": data.len(),
            "type": "SCALAR",
        }));
        idx
    }

    fn push_indices_u32(&mut self, data: &[u32]) -> usize {
        self.align();
        let byte_offset = self.bin.len();
        for v in data {
            self.bin.extend_from_slice(&v.to_le_bytes());
        }
        let view = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": data.len() * 4,
            "target": 34963
        }));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": 5125,
            "count": data.len(),
            "type": "SCALAR",
        }));
        idx
    }

    fn push_u8_vec4(&mut self, data: &[[u8; 4]], normalized: bool) -> usize {
        self.align();
        let byte_offset = self.bin.len();
        for v in data {
            self.bin.extend_from_slice(v);
        }
        let view = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": data.len() * 4,
        }));
        let idx = self.accessors.len();
        self.accessors.push(json!({
            "bufferView": view,
            "componentType": 5121,
            "count": data.len(),
            "type": "VEC4",
            "normalized": normalized,
        }));
        idx
    }

    fn push_bytes(&mut self, data: &[u8]) -> usize {
        self.align();
        let byte_offset = self.bin.len();
        self.bin.extend_from_slice(data);
        let view = self.buffer_views.len();
        self.buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": byte_offset,
            "byteLength": data.len(),
        }));
        view
    }
}

/// Write a `.glb` file.
pub fn write_glb(path: impl AsRef<Path>, req: &GltfExportRequest<'_>) -> Result<()> {
    let bytes = export_glb(req)?;
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Build an in-memory GLB (JSON + BIN chunks).
pub fn export_glb(req: &GltfExportRequest<'_>) -> Result<Vec<u8>> {
    if req.mesh.vertices.is_empty() || req.mesh.indices.is_empty() {
        return Err(InteropError::Message("mesh is empty".into()));
    }
    if req.mesh.indices.len() % 3 != 0 {
        return Err(InteropError::Message(
            "mesh indices must be triangles".into(),
        ));
    }
    let skinned = match (req.skin, req.bone_palette, req.skeleton) {
        (Some(s), Some(p), Some(sk)) => {
            if s.vertex_count() != req.mesh.vertices.len() {
                return Err(InteropError::Message(format!(
                    "skin streams cover {} verts, mesh has {}",
                    s.vertex_count(),
                    req.mesh.vertices.len()
                )));
            }
            if p.is_empty() {
                return Err(InteropError::Message("bone palette is empty".into()));
            }
            for &b in p {
                if usize::from(b) >= sk.bones.len() {
                    return Err(InteropError::Message(format!(
                        "palette bone {b} outside skeleton ({} bones)",
                        sk.bones.len()
                    )));
                }
            }
            Some((s, p, sk))
        }
        (None, None, _) => None,
        _ => {
            return Err(InteropError::Message(
                "skin export needs skeleton + skin streams + bone palette together".into(),
            ));
        }
    };

    let mut b = BinBuilder::new();

    let mut positions = Vec::with_capacity(req.mesh.vertices.len() * 3);
    let mut normals = Vec::with_capacity(req.mesh.vertices.len() * 3);
    let mut uvs = Vec::with_capacity(req.mesh.vertices.len() * 2);
    let mut colors = Vec::with_capacity(req.mesh.vertices.len() * 4);
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for v in &req.mesh.vertices {
        for i in 0..3 {
            positions.push(v.position[i]);
            normals.push(v.normal[i]);
            min_p[i] = min_p[i].min(v.position[i]);
            max_p[i] = max_p[i].max(v.position[i]);
        }
        uvs.push(v.uv[0]);
        uvs.push(v.uv[1]);
        colors.extend_from_slice(&v.color);
    }

    let pos_acc = b.push_f32(
        &positions,
        "VEC3",
        3,
        Some(json!([min_p[0], min_p[1], min_p[2]])),
        Some(json!([max_p[0], max_p[1], max_p[2]])),
    );
    let nrm_acc = b.push_f32(&normals, "VEC3", 3, None, None);
    let uv_acc = b.push_f32(&uvs, "VEC2", 2, None, None);
    let col_acc = b.push_f32(&colors, "VEC4", 4, None, None);

    let use_u16 = req.mesh.vertices.len() <= u16::MAX as usize
        && req.mesh.indices.iter().all(|&i| i <= u16::MAX as u32);
    let idx_acc = if use_u16 {
        let idxs: Vec<u16> = req.mesh.indices.iter().map(|&i| i as u16).collect();
        b.push_indices_u16(&idxs)
    } else {
        b.push_indices_u32(&req.mesh.indices)
    };

    let mut attributes = json!({
        "POSITION": pos_acc,
        "NORMAL": nrm_acc,
        "TEXCOORD_0": uv_acc,
        "COLOR_0": col_acc,
    });

    if let Some((streams, _, _)) = skinned {
        attributes["JOINTS_0"] = json!(b.push_u8_vec4(&streams.indices, false));
        attributes["WEIGHTS_0"] = json!(b.push_u8_vec4(&streams.weights, true));
    }

    let mut images: Vec<Value> = Vec::new();
    let mut textures_json: Vec<Value> = Vec::new();
    let mut tex_name_to_index: Vec<(String, usize)> = Vec::new();
    if req.options.embed_textures {
        for tex in req.textures {
            let rgba = tex.to_rgba8()?;
            let mut png = Vec::new();
            {
                let mut cursor = Cursor::new(&mut png);
                let encoder = image::codecs::png::PngEncoder::new(&mut cursor);
                use image::ImageEncoder;
                encoder.write_image(
                    &rgba,
                    tex.width,
                    tex.height,
                    image::ExtendedColorType::Rgba8,
                )?;
            }
            let view = b.push_bytes(&png);
            let image_index = images.len();
            images.push(json!({
                "name": tex.name,
                "mimeType": "image/png",
                "bufferView": view,
            }));
            let texture_index = textures_json.len();
            textures_json.push(json!({ "source": image_index, "sampler": 0 }));
            tex_name_to_index.push((tex.name.clone(), texture_index));
        }
    }

    let find_tex = |name: &Option<String>| -> Option<usize> {
        let name = name.as_ref()?;
        tex_name_to_index
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, i)| *i)
    };

    let mut materials_json: Vec<Value> = Vec::new();
    if req.materials.is_empty() {
        materials_json.push(json!({
            "name": "default",
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "metallicFactor": 0.0,
                "roughnessFactor": 0.8
            }
        }));
    } else {
        for m in req.materials {
            let mut pbr = json!({
                "baseColorFactor": m.base_color,
                "metallicFactor": m.metallic,
                "roughnessFactor": m.roughness,
            });
            if let Some(ti) = find_tex(&m.diffuse_texture) {
                pbr["baseColorTexture"] = json!({ "index": ti });
            }
            let mut mat = json!({
                "name": m.name,
                "pbrMetallicRoughness": pbr,
                "emissiveFactor": m.emissive,
            });
            if m.transparent {
                mat["alphaMode"] = json!("BLEND");
            } else if let Some(cut) = m.alpha_cutoff {
                mat["alphaMode"] = json!("MASK");
                mat["alphaCutoff"] = json!(cut);
            }
            if let Some(ti) = find_tex(&m.normal_texture) {
                mat["normalTexture"] = json!({ "index": ti });
            }
            materials_json.push(mat);
        }
    }

    let mut primitives: Vec<Value> = Vec::new();
    if req.mesh.submeshes.is_empty() {
        primitives.push(json!({
            "attributes": attributes,
            "indices": idx_acc,
            "material": 0,
        }));
    } else {
        for sm in &req.mesh.submeshes {
            let start = sm.index_start as usize;
            let end = start + sm.index_count as usize;
            if end > req.mesh.indices.len() {
                return Err(InteropError::Message(format!(
                    "submesh {} index range out of bounds",
                    sm.name
                )));
            }
            let slice = &req.mesh.indices[start..end];
            let sm_idx = if use_u16 {
                let idxs: Vec<u16> = slice.iter().map(|&i| i as u16).collect();
                b.push_indices_u16(&idxs)
            } else {
                b.push_indices_u32(slice)
            };
            let mat = sm.material_index.min(materials_json.len().saturating_sub(1));
            primitives.push(json!({
                "attributes": attributes,
                "indices": sm_idx,
                "material": mat,
            }));
        }
    }

    let mesh_json = json!({
        "name": req.mesh.name,
        "primitives": primitives,
    });

    let mut nodes: Vec<Value> = Vec::new();
    let mut scenes_root_children: Vec<usize> = Vec::new();
    let mut skin_json: Option<Value> = None;
    let mut bone_node_indices: Vec<usize> = Vec::new();

    let yup_rotation = json!([-0.70710677, 0.0, 0.0, 0.70710677]);

    if let Some((_streams, palette, sk)) = skinned {
        bone_node_indices = Vec::with_capacity(sk.bones.len());
        for (i, bone) in sk.bones.iter().enumerate() {
            bone_node_indices.push(nodes.len());
            nodes.push(json!({
                "name": if bone.name.is_empty() { format!("bone_{i}") } else { bone.name.clone() },
                "translation": bone.translation,
                "rotation": bone.rotation,
                "scale": bone.scale,
            }));
        }
        let (roots, children_of) = bone_hierarchy(sk, &bone_node_indices);
        for (i, kids) in children_of.into_iter().enumerate() {
            if !kids.is_empty() {
                nodes[bone_node_indices[i]]["children"] = json!(kids);
            }
        }

        let mut ibm = Vec::with_capacity(palette.len() * 16);
        for &bone in palette {
            let idx = usize::from(bone);
            let m = if idx < sk.inverse_binds.len() {
                sk.inverse_binds[idx]
            } else {
                glam::Mat4::IDENTITY.to_cols_array()
            };
            ibm.extend_from_slice(&m);
        }
        let ibm_acc = b.push_f32(&ibm, "MAT4", 16, None, None);
        let joints: Vec<usize> = palette
            .iter()
            .map(|&bone| bone_node_indices[usize::from(bone)])
            .collect();
        skin_json = Some(json!({
            "name": format!("{}_skin", req.name),
            "inverseBindMatrices": ibm_acc,
            "joints": joints,
        }));

        let mesh_node_index = nodes.len();
        nodes.push(json!({
            "name": req.mesh.name,
            "mesh": 0,
            "skin": 0,
        }));

        let mut kids = vec![mesh_node_index];
        kids.extend(roots);
        push_scene_roots(
            &mut nodes,
            &mut scenes_root_children,
            kids,
            req.options.y_up,
            &yup_rotation,
        );
    } else if let Some(sk) = req.skeleton {
        bone_node_indices = Vec::with_capacity(sk.bones.len());
        for (i, bone) in sk.bones.iter().enumerate() {
            bone_node_indices.push(nodes.len());
            nodes.push(json!({
                "name": if bone.name.is_empty() { format!("bone_{i}") } else { bone.name.clone() },
                "translation": bone.translation,
                "rotation": bone.rotation,
                "scale": bone.scale,
            }));
        }
        let (roots, children_of) = bone_hierarchy(sk, &bone_node_indices);
        for (i, kids) in children_of.into_iter().enumerate() {
            if !kids.is_empty() {
                nodes[bone_node_indices[i]]["children"] = json!(kids);
            }
        }
        let mesh_node_index = nodes.len();
        nodes.push(json!({
            "name": req.mesh.name,
            "mesh": 0,
        }));
        let mut kids = vec![mesh_node_index];
        kids.extend(roots);
        push_scene_roots(
            &mut nodes,
            &mut scenes_root_children,
            kids,
            req.options.y_up,
            &yup_rotation,
        );
    } else {
        let mesh_node_index = nodes.len();
        nodes.push(json!({
            "name": req.mesh.name,
            "mesh": 0,
        }));
        push_scene_roots(
            &mut nodes,
            &mut scenes_root_children,
            vec![mesh_node_index],
            req.options.y_up,
            &yup_rotation,
        );
    }

    let mut animations: Vec<Value> = Vec::new();
    if !req.clips.is_empty() && !bone_node_indices.is_empty() {
        for clip in req.clips {
            let mut channels = Vec::new();
            let mut samplers = Vec::new();
            for (bone_i, keys) in clip.tracks.iter().enumerate() {
                if keys.is_empty() || bone_i >= bone_node_indices.len() {
                    continue;
                }
                let target = bone_node_indices[bone_i];
                let times: Vec<f32> = keys.iter().map(|k| k.time).collect();
                let t_min = times.first().copied().unwrap_or(0.0);
                let t_max = times.last().copied().unwrap_or(0.0);
                let time_acc = b.push_f32(
                    &times,
                    "SCALAR",
                    1,
                    Some(json!([t_min])),
                    Some(json!([t_max])),
                );
                let mut translations = Vec::with_capacity(keys.len() * 3);
                let mut rotations = Vec::with_capacity(keys.len() * 4);
                let mut scales = Vec::with_capacity(keys.len() * 3);
                for k in keys {
                    translations.extend_from_slice(&k.translation);
                    rotations.extend_from_slice(&k.rotation);
                    scales.extend_from_slice(&k.scale);
                }
                let tr_acc = b.push_f32(&translations, "VEC3", 3, None, None);
                let rot_acc = b.push_f32(&rotations, "VEC4", 4, None, None);
                let sc_acc = b.push_f32(&scales, "VEC3", 3, None, None);
                for (path, output) in [
                    ("translation", tr_acc),
                    ("rotation", rot_acc),
                    ("scale", sc_acc),
                ] {
                    let sampler = samplers.len();
                    samplers.push(json!({
                        "input": time_acc,
                        "interpolation": "LINEAR",
                        "output": output,
                    }));
                    channels.push(json!({
                        "sampler": sampler,
                        "target": { "node": target, "path": path },
                    }));
                }
            }
            if !channels.is_empty() {
                animations.push(json!({
                    "name": clip.name,
                    "samplers": samplers,
                    "channels": channels,
                }));
            }
        }
    }

    while b.bin.len() % 4 != 0 {
        b.bin.push(0);
    }

    let mut root = json!({
        "asset": {
            "version": "2.0",
            "generator": "OpenRage openrage-interop",
            "copyright": "OpenRage normalized export — not Rockstar content"
        },
        "scene": 0,
        "scenes": [{ "name": req.name, "nodes": scenes_root_children }],
        "nodes": nodes,
        "meshes": [mesh_json],
        "accessors": b.accessors,
        "bufferViews": b.buffer_views,
        "buffers": [{ "byteLength": b.bin.len() }],
        "materials": materials_json,
    });
    if !images.is_empty() {
        root["images"] = json!(images);
        root["textures"] = json!(textures_json);
        root["samplers"] = json!([{
            "magFilter": 9729,
            "minFilter": 9987,
            "wrapS": 10497,
            "wrapT": 10497
        }]);
    }
    if let Some(skin) = skin_json {
        root["skins"] = json!([skin]);
    }
    if !animations.is_empty() {
        root["animations"] = json!(animations);
    }

    let mut json_chunk = serde_json::to_vec(&root)?;
    while json_chunk.len() % 4 != 0 {
        json_chunk.push(b' ');
    }

    let total = 12 + 8 + json_chunk.len() + 8 + b.bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&0x4654_6C67u32.to_le_bytes()); // glTF
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json_chunk.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes()); // JSON
    out.extend_from_slice(&json_chunk);
    out.extend_from_slice(&(b.bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes()); // BIN\0
    out.extend_from_slice(&b.bin);
    Ok(out)
}

fn bone_hierarchy(sk: &ParsedSkeleton, bone_node_indices: &[usize]) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut children_of: Vec<Vec<usize>> = vec![Vec::new(); sk.bones.len()];
    let mut roots: Vec<usize> = Vec::new();
    for (i, bone) in sk.bones.iter().enumerate() {
        let parent = sk
            .parent_indices
            .get(i)
            .copied()
            .unwrap_or(bone.parent_index);
        if parent < 0 || parent as usize >= sk.bones.len() {
            roots.push(bone_node_indices[i]);
        } else {
            children_of[parent as usize].push(bone_node_indices[i]);
        }
    }
    (roots, children_of)
}

fn push_scene_roots(
    nodes: &mut Vec<Value>,
    scenes_root_children: &mut Vec<usize>,
    kids: Vec<usize>,
    y_up: bool,
    yup_rotation: &Value,
) {
    if y_up {
        let root = nodes.len();
        nodes.push(json!({
            "name": "OpenRage_YUp",
            "rotation": yup_rotation,
            "children": kids,
        }));
        scenes_root_children.push(root);
    } else {
        scenes_root_children.extend(kids);
    }
}

fn align4(n: usize) -> usize {
    (n + 3) & !3
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_animation::TrsKey;
    use openrage_assets::{FixtureAsset, ParsedBone, ParsedSkeleton, SkinStreams};

    fn two_bone_skel() -> ParsedSkeleton {
        ParsedSkeleton {
            bones: vec![
                ParsedBone {
                    name: "root".into(),
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    translation: [0.0, 0.0, 0.0],
                    scale: [1.0, 1.0, 1.0],
                    parent_index: -1,
                    next_sibling: -1,
                    flags: 0,
                    index: 0,
                    tag: 0,
                },
                ParsedBone {
                    name: "spine".into(),
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    translation: [0.0, 1.0, 0.0],
                    scale: [1.0, 1.0, 1.0],
                    parent_index: 0,
                    next_sibling: -1,
                    flags: 0,
                    index: 1,
                    tag: 11816,
                },
            ],
            parent_indices: vec![-1, 0],
            local_transforms: vec![glam::Mat4::IDENTITY.to_cols_array(); 2],
            inverse_binds: vec![
                glam::Mat4::IDENTITY.to_cols_array(),
                glam::Mat4::from_translation(glam::Vec3::new(0.0, -1.0, 0.0)).to_cols_array(),
            ],
            transform_unk: vec![[0.0; 4]; 2],
            diagnostics: Vec::new(),
        }
    }

    #[test]
    fn exports_complex_prop_glb_header() {
        let scene = FixtureAsset::demo_complex_prop().scene;
        let bytes = export_glb(&GltfExportRequest {
            name: "prop",
            mesh: &scene.mesh,
            materials: &scene.materials,
            textures: &scene.textures,
            skeleton: None,
            skin: None,
            bone_palette: None,
            clips: &[],
            options: GltfExportOptions::default(),
        })
        .unwrap();
        assert_eq!(&bytes[0..4], b"glTF");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
        assert!(bytes.len() > 1000);
    }

    #[test]
    fn exports_skinned_mesh_with_clip() {
        let scene = FixtureAsset::demo_complex_prop().scene;
        let n = scene.mesh.vertices.len();
        let streams = SkinStreams {
            indices: vec![[0, 1, 0, 0]; n],
            weights: vec![[200, 55, 0, 0]; n],
        };
        let palette = [0u16, 1];
        let skel = two_bone_skel();
        let clip = IndependentClip {
            name: "wave".into(),
            duration: 1.0,
            tracks: vec![
                vec![TrsKey {
                    time: 0.0,
                    translation: [0.0, 0.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0, 1.0, 1.0],
                }],
                vec![
                    TrsKey {
                        time: 0.0,
                        translation: [0.0, 1.0, 0.0],
                        rotation: [0.0, 0.0, 0.0, 1.0],
                        scale: [1.0, 1.0, 1.0],
                    },
                    TrsKey {
                        time: 1.0,
                        translation: [0.0, 1.0, 0.0],
                        rotation: [0.0, 0.0, 0.70710677, 0.70710677],
                        scale: [1.0, 1.0, 1.0],
                    },
                ],
            ],
        };
        let bytes = export_glb(&GltfExportRequest {
            name: "skinned",
            mesh: &scene.mesh,
            materials: &scene.materials,
            textures: &scene.textures,
            skeleton: Some(&skel),
            skin: Some(&streams),
            bone_palette: Some(&palette),
            clips: &[clip],
            options: GltfExportOptions::default(),
        })
        .unwrap();
        let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let json = std::str::from_utf8(&bytes[20..20 + json_len]).unwrap();
        assert!(json.contains("\"skins\""));
        assert!(json.contains("\"animations\""));
        assert!(json.contains("JOINTS_0"));
        assert!(json.contains("WEIGHTS_0"));
        assert!(json.contains("OpenRage_YUp"));
    }

    #[test]
    fn write_glb_roundtrips_to_disk() {
        let scene = FixtureAsset::demo_complex_prop().scene;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("prop.glb");
        write_glb(
            &path,
            &GltfExportRequest {
                name: "prop",
                mesh: &scene.mesh,
                materials: &scene.materials,
                textures: &scene.textures,
                skeleton: None,
                skin: None,
                bone_palette: None,
                clips: &[],
                options: GltfExportOptions {
                    y_up: false,
                    embed_textures: true,
                },
            },
        )
        .unwrap();
        let on_disk = std::fs::read(&path).unwrap();
        assert_eq!(&on_disk[0..4], b"glTF");
    }

    #[test]
    fn rejects_partial_skin_inputs() {
        let mesh = Mesh {
            name: "x".into(),
            vertices: vec![openrage_assets::Vertex::pos(0.0, 0.0, 0.0); 3],
            indices: vec![0, 1, 2],
            submeshes: vec![],
            orkb_ids: vec![],
        };
        let err = export_glb(&GltfExportRequest {
            name: "bad",
            mesh: &mesh,
            materials: &[],
            textures: &[],
            skeleton: Some(&two_bone_skel()),
            skin: Some(&SkinStreams {
                indices: vec![[0, 0, 0, 0]; 3],
                weights: vec![[255, 0, 0, 0]; 3],
            }),
            bone_palette: None,
            clips: &[],
            options: GltfExportOptions::default(),
        })
        .unwrap_err();
        assert!(err.to_string().contains("together"), "{err}");
    }
}
