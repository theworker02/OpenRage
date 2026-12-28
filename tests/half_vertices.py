# Every possible half gets its day in court.
"""Cross-check OpenRage's interleaved Half2 and Half4 paths against Python struct.

Run from any directory with Python 3.9+ and Cargo. No Python packages required.
"""
import argparse
import math
from pathlib import Path
import struct
import subprocess
import unittest

ROOT = Path(__file__).resolve().parents[1]
COUNT = 1 << 16
# See research/specifications/vertex-declaration.md. Position, TexCoord0, Tangent.
HEADER = struct.pack("<IHBBQ", 0x4041, 24, 0, 3, 6 | (1 << 24) | (3 << 56))
VERTEX = struct.Struct("<3f6H")
OUTPUT = struct.Struct("<6f")
LANES = ("u", "v", "tx", "ty", "tz", "tw")


def channels(bits):
    # Each permutation spans all encodings. Different neighbors expose lane
    # swaps, byte-order errors, incorrect offsets and cross-vertex reads.
    return (bits, bits ^ 0x8000, bits ^ 0x03FF, bits ^ 0x7C00,
            bits ^ 0xFFFF, (bits + 1) % COUNT)


def decode(inputs):
    payload = bytearray(HEADER)
    for bits in inputs:
        payload.extend(VERTEX.pack(1.0, -2.0, 0.5, *channels(bits)))
    result = subprocess.run(
        ["cargo", "run", "--locked", "--quiet", "-p", "openrage-assets",
         "--example", "half_vertex_probe"],
        input=payload, stdout=subprocess.PIPE, cwd=ROOT, check=True,
    )
    if len(result.stdout) != len(inputs) * OUTPUT.size:
        raise ValueError("decoder returned an incomplete or oversized stream")
    return result.stdout


class HalfVertex(unittest.TestCase):
    def __init__(self, bits, decoded):
        super().__init__()
        self.bits = bits
        self.decoded = decoded

    def id(self):
        return f"half_vertex_0x{self.bits:04x}"

    def __str__(self):
        return self.id()

    def runTest(self):
        for lane, raw, actual in zip(LANES, channels(self.bits), self.decoded):
            expected, = struct.unpack("<e", raw.to_bytes(2, "little"))
            context = f"{lane} input=0x{raw:04x}"
            if math.isnan(expected):
                # Floating-point conversions may quiet NaNs or change payloads.
                self.assertTrue(math.isnan(actual), context)
            else:
                # Byte comparison distinguishes positive and negative zero.
                self.assertEqual(struct.pack("<f", actual), struct.pack("<f", expected), context)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bits", type=lambda s: int(s, 0), help="replay one pattern, e.g. 0x8000")
    args = parser.parse_args()
    if args.bits is not None and not 0 <= args.bits < COUNT:
        parser.error("--bits must fit an unsigned 16-bit word")
    inputs = range(COUNT) if args.bits is None else [args.bits]
    output = decode(inputs)
    suite = unittest.TestSuite(HalfVertex(bits, row)
                               for bits, row in zip(inputs, OUTPUT.iter_unpack(output)))
    result = unittest.TextTestRunner(verbosity=0, failfast=True).run(suite)
    return 0 if result.wasSuccessful() and result.testsRun == len(inputs) else 1


if __name__ == "__main__":
    raise SystemExit(main())
