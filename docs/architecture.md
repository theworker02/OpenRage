# Architecture (Phase 2)

```
┌──────────── openrage-viewer / inspect / mcp / research ────────────┐
│                         tools/                                      │
└──────────────┬─────────────────────────┬────────────────────────────┘
               │                         │
        openrage-runtime          openrage-orkb (YAML→FTS5)
               │
     ┌─────────┼─────────┬──────────┬──────────┐
  streaming  world   physics   render   assets
               │                   │         │
              ymap               wgpu      ydr/ytd
              ytyp                         mesh/tex/mat
              ybn                            │
                                          openrage-rsc
                                          openrage-rpf
                                          openrage-vfs
```

Confidence (research) and status (implementation) are tracked separately in ORKB.

## Host boundary

`openrage-runtime` exposes engine-neutral `TransformProvider`, `TransformSink`,
`MeshSink`, `LightSink`, `AudioBackend`, `InputSource`, and `FileSystem` contracts.
They use only OpenRage core values—never Unity, Unreal, window, or GPU types.

`BridgeSession` owns explicit timing and transform ownership. A host chooses either
`TransformAuthority::Core` (the core pushes post-simulation transforms) or
`TransformAuthority::Host` (the core pulls host transforms before simulation). It
runs scripts once per visible frame and game systems in bounded fixed steps; it has
no hidden background tick or global scene mutation. This is the supported foundation
for a standalone frontend or a future Unity/Unreal adapter, not a shipped plugin.

## Native traffic view

The viewer links openrage-runtime and drives Engine gameplay for both
windowed and headless traffic. A cached procedural road mesh is combined
with vehicle, pedestrian and signal geometry on simulation changes.
The character window shares its surface, event loop and mouse handling
with this mode. See [road traffic](../research/specifications/road-traffic.md).

The street renderer requests four-sample anti-aliasing for RGBA8 and BGRA8
targets and resolves into the ordinary output view. Depth and color buffers
resize together. Other viewer modes retain single-sample defaults. The street
view uses a separate depth pass and a 2048-square sun shadow map covering
84 metres around the camera target. A texel-aligned projection reduces
shimmer. The fragment shader filters nine depth comparisons and fades
shadows near the edge. Street materials use the first UV channel to select
glass, pavement and grass. The sky reflection is an approximation. The
ordinary asset viewer retains its textured pipeline. Equal-sized street
meshes reuse GPU buffers. Tree placement is capped at 180 per scene.

Windowed drive mode samples keyboard input and advances physics before
each 60 Hz gameplay step. Scene-authored buildings supply the same centers
and wall dimensions to rendering, pedestrian routing and vehicle contacts.
See [WGSL comparison sampling](https://www.w3.org/TR/WGSL/#textureSampleCompareLevel-builtin)
and [WebGPU shadow mapping](https://webgpufundamentals.org/webgpu/lessons/webgpu-shadows.html).
