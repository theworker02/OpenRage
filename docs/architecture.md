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
