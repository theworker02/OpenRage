# Character assembly — ORKB `norm.character`

Pipeline (evidence-backed steps only):

1. Resolve drawable dictionary (YDD) / fragment (YFT) / textures (YTD)
2. Parse skeleton from drawable `@0x18` when present
3. Select component drawables by name/hash (OpenRage fixture convention)
4. Bind materials/textures already decoded by shader/YTD paths
5. Validate bone tags referenced by attachments when known

**Unknown:** YMT component maps, cloth, facial morphs, freemode metadata.
**Blocked:** GPU skinning until weight streams are specified + tested.
