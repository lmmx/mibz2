"""Replay the two payload witnesses with libbzip2 and price the census."""

import bz2
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
hard = bytes.fromhex("425a6831314159265359a90be5f000000040004000200020a0280000c5dc914e14242a42f97c00")
soft = bytes.fromhex("425a68313141592653599c70cfe80000000400300020002100808c5dc914e1424271c33fa0")


def flip(data, bit):
    buf = bytearray(data)
    buf[bit // 8] ^= 128 >> (bit % 8)
    return bytes(buf)


assert bz2.decompress(soft) == bz2.decompress(flip(soft, 206 + 4)) == b"AAA"
assert bz2.decompress(hard) == bytes(52428)
for i in range(18):
    try:
        changed = bz2.decompress(flip(hard, 208 + i))
    except (OSError, ValueError):
        continue
    assert changed != bytes(52428)

counts = json.loads((HERE / "counts.json").read_text())
prices = json.loads((HERE.parents[1] / "cost-map/results/i9-prices.json").read_text())
spec = json.loads((HERE.parents[2] / "bench/wikidata.json").read_text())
p = prices["atlas_primitives"]
c = prices["counts_x4"]
size = 4 * spec["corpus_bytes"]
out = int(c["out_bytes_all"])
assert out == 4 * sum(w["decoded_bytes"] for w in spec["windows"])
read = p["seq_read_l1l2_byte"]["ns_10t"] / 1e6
emit = p["word_copy_chunk32_byte"]["ns_10t"] / 1e6
lines = counts["mandatory_cells"]["512"]
print("bit probes >=", counts["disjoint_payload_edits"] + counts["singleton_marker_crc"])
print("byte probes >=", counts["disjoint_payload_byte_edits"] + counts["singleton_marker_crc"] // 8)
print("aligned line probes", lines, "to", (size + 63) // 64)
print("32-byte writes", (out + 31) // 32)
print("hot CPU ms, output", out * emit)
print("with line probes", out * emit + lines * 64 * read)
print("with full byte scan", out * emit + size * read)
print("open output", c["out_bytes"] * emit)
print("F0", c["n"] * emit + 2 * c["mtf_runs"] * read)
print("DRAM wall ms, read, write", size * p["seq_read_dram_byte"]["ns_10t_wall"] / 1e6,
      out * p["seq_write_dram_byte"]["ns_10t_wall"] / 1e6)
