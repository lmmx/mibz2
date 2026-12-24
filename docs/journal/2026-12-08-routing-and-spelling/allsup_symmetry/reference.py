#!/usr/bin/env python3
"""Independent backwards LF oracle. No experiment sources are imported."""

from array import array
import csv
from hashlib import sha256
import json
from pathlib import Path
import sys


def reference(L, primary):
    hist = [0] * 256
    for ch in L:
        hist[ch] += 1
    offset = 0
    for ch, count in enumerate(hist):
        hist[ch], offset = offset, offset + count
    lf = array("I")
    for ch in L:
        lf.append(hist[ch])
        hist[ch] += 1
    out = bytearray(len(L))
    row = primary
    for i in reversed(range(len(L))):
        out[i] = L[row]
        row = lf[row]
        if row == primary and i:
            raise ValueError("short cycle on admitted input")
    if row != primary:
        raise ValueError("not a cycle")
    return out


def main():
    path = Path(sys.argv[1])
    blocks = json.loads((path / "manifest.json").read_text())["blocks"]
    out = csv.writer(sys.stdout, lineterminator="\n")
    out.writerow(["block", "n", "primary", "runs", "L_sha256", "before_RLE1_sha256"])
    for b in sorted(blocks, key=lambda x: x["provenance"]["large_block_index"]):
        ident = b["provenance"]["large_block_index"]
        data = (path / f"block-{ident}.L").read_bytes()
        runs = 1 + sum(x != y for x, y in zip(data, data[1:]))
        if (len(data), runs, sha256(data).hexdigest()) != (b["n"], b["r"], b["sha256"]):
            raise ValueError(b["file"])
        output = reference(data, b["primary_index"])
        out.writerow(
            [ident, len(data), b["primary_index"], runs, b["sha256"], sha256(output).hexdigest()]
        )
        if len(sys.argv) > 2:
            (Path(sys.argv[2]) / f"block-{ident}.raw").write_bytes(output)


if __name__ == "__main__":
    main()
