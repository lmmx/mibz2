"""Add no-op Huffman table length steps on a locally generated valid stream."""

import bz2
from pathlib import Path

raw = b"whole placement"
bits = "".join(f"{b:08b}" for b in bz2.compress(raw))
offset = 32 + 48 + 32 + 1 + 24
groups = int(bits[offset : offset + 16], 2).bit_count()
offset += 16 + groups * 16 + 3
selectors = int(bits[offset : offset + 15], 2)
offset += 15
for _ in range(selectors):
    offset = bits.index("0", offset) + 1
assert 0 < int(bits[offset : offset + 5], 2) < 20
offset += 5
# Each 1011 increases the code length, then restores it.
padded = bits[:offset] + "1011" * 4 + bits[offset:]
data = int(padded, 2).to_bytes(len(padded) // 8, "big")
assert bz2.decompress(data) == raw
at = (offset + 7) // 8
pad = data[at : at + 1]
assert bz2.decompress(data[:at] + pad * 8192 + data[at:]) == raw
Path("target/padded.bz2").write_bytes(data)
with Path("target/overlong.bz2").open("wb") as output:
    output.write(data[:at])
    for _ in range(69):
        output.write(pad * (1 << 20))
    output.write(data[at:])
