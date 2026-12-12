# Normalized assets — ORKB `norm.*`

OpenRage rendering consumes engine-native types independent of Rage packing:

- `Mesh` / `Vertex` / `SubMesh`
- `TextureImage` (+ sRGB flag)
- `Material` (approximations; Rage shader params kept as metadata)

Interchange inspiration: glTF (`src.gltf`). Not a Rockstar format.
