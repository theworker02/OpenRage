# Engine interchange (Blender / Unreal / Unity)

OpenRage is a **clean-room Rage-compatible toolkit**, not a drop-in RAGE, Unreal, or Unity
engine. The supported bridge into those tools is **glTF 2.0 binary (`.glb`)**.

| Target | How to ingest OpenRage data |
|--------|-----------------------------|
| **Blender** | File → Import → glTF 2.0, or `tools/blender/import_openrage_glb.py` |
| **Unreal Engine** | Content Browser → Import `.glb` (UE5 Datasmith/glTF importer) |
| **Unity** | Add `.glb` under `Assets/` (Unity glTFast or built-in glTF package) |

Native Unreal/Unity plugins and a full Sollumz-style Blender addon are **out of scope**
for this slice. glTF is the format all three already understand.

## Export

```bash
# Synthetic prop (no skeleton)
cargo run -p openrage-inspect -- export-gltf --demo prop -o prop.glb

# Synthetic skinned mesh + wave clip (OpenRAGE-authored, not retail)
cargo run -p openrage-inspect -- export-gltf --demo skin -o skin.glb

# User-owned .ydr / .orasset.json (must already be on disk; no RPF decryption)
cargo run -p openrage-inspect -- export-gltf path/to/model.ydr -o model.glb
```

Flags:

- `--z-up` — skip the `OpenRage_YUp` root rotation (default export is Y-up for glTF)
- `--no-textures` — omit embedded PNGs

## What is in the GLB

- Mesh: `POSITION`, `NORMAL`, `TEXCOORD_0`, `COLOR_0`, triangle indices
- Materials: metallic-roughness approximation from `norm.material`
- Textures: embedded PNG when present
- Skeleton: bone nodes from `ParsedSkeleton` TRS
- Skin: `JOINTS_0` / `WEIGHTS_0` + `skins[]` with inverse bind matrices (when streams + palette exist)
- Animations: OpenRage `IndependentClip` curves as glTF TRS channels

## How this relates to RAGE (public facts only)

Public readers (CodeWalker VertexType, primase-gta skin pass, blancodagoat clothing notes)
agree that GTA V skinned geometry carries per-vertex `BlendWeights`/`BlendIndices` and a
geometry bone palette. The engine resolves palette slots to bone matrices
(`pose * inverse_bind`) and blends in the **vertex shader**. OpenRage's export writes the
same streams into glTF so Blender/UE/Unity can skin with their own shaders. That is
**interop**, not a claim of engine shader parity.

## Retail assets

Enhanced install RPFs use encryption OpenRage will **not** decrypt. Export only works on:

- fixtures / demos we author, or
- `.ydr` / `.orasset.json` files you already extracted yourself.

## Blender helper

```bash
blender --python tools/blender/import_openrage_glb.py -- skin.glb
```

The script calls Blender's built-in glTF importer. Edit animations in Blender, then
re-export glTF for Unreal/Unity if needed.
