# Public tooling review — 2026-12-11

This note records a source review only. It does not authorize source-code reuse,
introduce a binary layout, or increase compatibility confidence.

## Reviewed references

- `src.ragekit` / `src.ragekit-docs`: public tooling and documentation covering
  RPF/RSC resources, map data, audio containers, and audio configuration.
- `src.rage-engine-formats`: a GPL Rust reader whose public scope includes RPF7,
  RSC7, resources, maps, clip dictionaries, and bounded-input error handling.
- `src.codewalker` and the existing script-source records remain the citation path
  for future evidence-gated format work.

## Safe conclusions for OpenRage

1. A local, typed authored-script workflow can be useful without accepting or
   decoding a commercial bytecode format. OpenScript and `openrage compile-script`
   follow that boundary.
2. AWC/REL, YSC, and compressed YCD work remain separate evidence-gated projects.
   No layout or decoder was added from this review.
3. Rust format libraries are useful comparison targets for error handling and input
   bounds, but GPL or unclear-license implementations are not linked, vendored, or
   translated into OpenRage.

## Follow-up gate

Before any parser work, add or update an ORKB format record with independently
reviewed sources, exact scope, synthetic fixtures, and explicit limitations.
