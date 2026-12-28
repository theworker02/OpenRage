# Verification

[![Workspace checks](https://img.shields.io/github/actions/workflow/status/theworker02/OpenRage/orkb-and-tests.yml?branch=main&style=flat-square&label=workspace%20CI)](https://github.com/theworker02/OpenRage/actions/workflows/orkb-and-tests.yml)
[![Latest release](https://img.shields.io/github/v/release/theworker02/OpenRage?style=flat-square&color=14735C&label=release&sort=date)](https://github.com/theworker02/OpenRage/releases/latest)

From the repository root, run `cargo test --locked --workspace -- --test-threads=1`.
Serial execution avoids concurrent graphics device teardown on Windows. The
animation benchmark is opt-in. The fixtures here are synthetic.

## Half-precision vertex conformance

Run `python tests/half_vertices.py` with Python 3.9+ and Cargo. No pip packages,
game files or network services are required. Cargo may fetch locked dependencies
on the first build. To isolate a pattern, use `python tests/half_vertices.py --bits 0x8000`.
For failures involving adjacent vertices, rerun the full stream.

Python generates an interleaved Float3 position, Half2 UV and Half4 tangent
stream using the [documented layout](../research/specifications/vertex-declaration.md).
A single Rust process parses the declaration and decodes the stream with
`openrage_assets::vertex::decode_mesh`. Each of the 65,536 Python unittest cases
checks one row. Each lane visits every binary16 encoding exactly once, in a
different order to expose swapped lanes. A case checks all six lanes together.

The independent oracle is Python's [struct e format](https://docs.python.org/3/library/struct.html#format-characters).
For finite values, infinities and signed zeros, compare the exact binary32
bytes. For NaNs, require NaN classification only. Payload preservation and
signaling behavior are outside this check. See also the
[OpenEXR half overview](https://openexr.com/en/latest/TechnicalIntroduction.html#the-half-data-type).

This is exhaustive numeric coverage of one vertex layout. It does not establish
support for complete retail drawables or other layouts. The Python count is
separate from the Rust workspace test count.
