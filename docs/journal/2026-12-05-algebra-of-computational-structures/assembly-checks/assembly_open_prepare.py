"""Recover the frozen corpus and write its CRC-checked blocks for assembly_open_census.cpp.

Usage: python3 assembly_open_prepare.py WINDOWS_DIR OUTPUT_DIR
WINDOWS_DIR is bench-data:windows/wikidata-20261019, including wikidata.json.
"""

import bz2
import hashlib
import json
import re
import struct
import sys
from pathlib import Path


def bits(data):
    return "".join(format(b, "08b") for b in data)


def padded(bitstring):
    bitstring += "0" * (-len(bitstring) % 8)
    return int(bitstring, 2).to_bytes(len(bitstring) // 8, "big")


def recover(source, output):
    spec = json.loads((source / "wikidata.json").read_text())
    output.mkdir(exist_ok=True, parents=True)
    block_magic = bits(bytes.fromhex("314159265359"))
    end_magic = bits(bytes.fromhex("177245385090"))
    patterns = re.compile(block_magic + "|" + end_magic)
    corpus = hashlib.sha256()
    blocks = 0
    for w in spec["windows"]:
        data = (source / (w["name"] + ".bin")).read_bytes()
        assert hashlib.sha256(data).hexdigest() == w["sha256"]
        raw = bits(data)
        markers = list(patterns.finditer(raw))
        pieces = []
        checksum = 0
        for mark, following in zip(markers, markers[1:]):
            if mark.group() != block_magic:
                continue
            encoded = raw[mark.start() : following.start()]
            crc = encoded[48:80]
            assert encoded[80] == "0"  # unrandomised
            primary = int(encoded[81:105], 2)
            single = b"BZh9" + padded(encoded + end_magic + crc)
            decoded = bz2.decompress(single)
            (output / f"{blocks:03d}.coded").write_bytes(single)
            with (output / f"{blocks:03d}.block").open("wb") as f:
                f.write(struct.pack("<I", primary))
                f.write(decoded)
            blocks += 1
            pieces.append(encoded)
            checksum = (((checksum << 1) & 0xFFFFFFFF) | (checksum >> 31)) ^ int(crc, 2)
        assert len(pieces) == w["blocks"]
        stream = b"BZh9" + padded("".join(pieces) + end_magic + format(checksum, "032b"))
        assert len(stream) == w["stream_bytes"]
        corpus.update(stream)
    assert corpus.hexdigest() == spec["corpus_sha256"]
    print(f"{blocks} CRC-checked blocks, corpus {corpus.hexdigest()}")


if __name__ == "__main__":
    recover(Path(sys.argv[1]), Path(sys.argv[2]))
