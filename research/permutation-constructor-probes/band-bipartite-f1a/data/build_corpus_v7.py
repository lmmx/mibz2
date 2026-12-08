"""Reconstruct only the pinned corpus; reject any deviation from its known digest.

The ordinary examples/windows verifier needs lbzip2. This diagnostic preparation
uses the existing immutable compressed windows and Python's libbzip2 decoder.
It is not a general bzip2 parser: marker coincidences or different inputs are
rejected by the mandatory per-window and final corpus identities.
"""
import bz2
import hashlib
import json
import subprocess
from pathlib import Path

spec = json.loads(Path("bench/wikidata.json").read_text())
block_magic = f"{0x314159265359:048b}"
end_magic = f"{0x177245385090:048b}"
streams = []
for window in spec["windows"]:
    name = window["name"] + ".bin"
    data = subprocess.check_output(
        ["git", "show", f"origin/bench-data:{spec['windows_dir']}/{name}"]
    )
    assert hashlib.sha256(data).hexdigest() == window["sha256"]
    bits = "".join(f"{byte:08b}" for byte in data)
    markers = []
    for magic in [block_magic, end_magic]:
        start = 0
        while (at := bits.find(magic, start)) != -1:
            markers.append((at, magic == block_magic))
            start = at + 48
    markers.sort()
    blocks = []
    combined_crc = 0
    for (start, is_block), (end, _) in zip(markers, markers[1:]):
        if not is_block:
            continue
        crc = int(bits[start + 48 : start + 80], 2)
        combined_crc = (((combined_crc << 1) | (combined_crc >> 31)) ^ crc) & 0xFFFFFFFF
        blocks.append(bits[start:end])
    stream_bits = "".join(f"{byte:08b}" for byte in b"BZh9") + "".join(blocks)
    stream_bits += end_magic + f"{combined_crc:032b}"
    stream_bits += "0" * (-len(stream_bits) % 8)
    stream = int(stream_bits, 2).to_bytes(len(stream_bits) // 8, "big")
    decoded = bz2.decompress(stream)  # validates every block and combined CRC
    print(f"{name}: {len(blocks)} blocks, {len(decoded)} decoded bytes, CRC verified")
    streams.append(stream)
corpus = b"".join(streams)
digest = hashlib.sha256(corpus).hexdigest()
assert digest == spec["corpus_sha256"], (digest, spec["corpus_sha256"])
Path("corpora").mkdir(exist_ok=True)
Path("corpora/wikidata.bz2").write_bytes(corpus)
print(f"canonical corpus: {len(corpus)} bytes, SHA-256 {digest}")
