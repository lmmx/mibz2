"""Reconstruct the pinned corpus from bench-data. Cache L, primary and CRC."""
import hashlib
import json
import struct
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research/explorations/ground-up-decoder"))
import bz  # noqa: E402

PIN = "21f17ee6f953542e4b5af5fb3642739f47c90245"


def bits(x, n):
    return np.unpackbits(np.frombuffer(x.to_bytes(8, "big"), "u1"))[-n:]


def windows(spec, out):
    for w in spec["windows"]:
        path = f'{PIN}:{spec["windows_dir"]}/{w["name"]}.bin'
        data = subprocess.check_output(["git", "show", path], cwd=ROOT)
        assert hashlib.sha256(data).hexdigest() == w["sha256"]
        stream = np.unpackbits(np.frombuffer(data, "u1"))
        chunks = [bits(0x425A6839, 32)]
        crc = 0
        starts = bz.find_blocks(data)[:w["blocks"]]
        assert len(starts) == w["blocks"]
        for start in starts:
            b = bz.decode_block(data, start)
            chunks.append(stream[start:b["endbit"]])
            crc = ((crc << 1 | crc >> 31) & 0xFFFFFFFF) ^ b["crc"]
            out.write(struct.pack("<III", len(b["L"]), b["orig"], b["crc"]))
            out.write(b["L"].tobytes())
        chunks.extend([bits(0x177245385090, 48), bits(crc, 32)])
        yield np.packbits(np.concatenate(chunks)).tobytes()


if __name__ == "__main__":
    spec = json.loads((ROOT / "bench/wikidata.json").read_text())
    with Path(sys.argv[1]).open("wb") as f:
        digest = hashlib.sha256(b"".join(windows(spec, f))).hexdigest()
        assert digest == spec["corpus_sha256"]
        print("reconstructed", digest)
