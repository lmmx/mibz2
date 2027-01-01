"""Decode each block independently with libbzip2. Accept no spurious marker or output."""

import bz2
import hashlib
import re
import sys
from pathlib import Path

from physical import DATA
from timing import write

BLOCK = 0x314159265359
END = 0x177245385090


def markers(raw):
    # Interior five bytes identify a candidate even at non-byte alignment.
    for magic in [BLOCK, END]:
        for offset in range(8):
            suffix = (magic << (8 - offset)).to_bytes(7, "big")[1:6]
            for match in re.finditer(re.escape(suffix), raw):
                i = match.start() - 1
                bits = int.from_bytes(raw[i : i + 7], "big") >> (8 - offset)
                if bits & ((1 << 48) - 1) == magic:
                    yield 8 * i + offset, magic


def extract(src, a, b):
    h = (b + 7) // 8
    payload = int.from_bytes(src[a // 8 : h], "big") >> (8 * h - b)
    n = b - a
    payload &= (1 << n) - 1
    assert payload >> (n - 48) == BLOCK
    crc = payload >> (n - 80) & 0xFFFFFFFF
    tail = (payload << 80) | END << 32 | crc
    return bz2.decompress(b"BZh9" + (tail << (-n % 8)).to_bytes((n + 87) // 8, "big"))


def main(path):
    rows = []
    for line in (DATA / "inputs.tsv").read_text().splitlines():
        name, encoded, size, digest = line.split()
        raw = (path / (name + ".bz2")).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == encoded
        entries = sorted(markers(raw))
        assert entries[-1][1] == END
        total = 0
        h = hashlib.sha256()
        place = 0
        for (a, kind), (b, _) in zip(entries, entries[1:]):
            if kind == BLOCK:
                chunk = extract(raw, a, b)
                h.update(chunk)
                rows.append(dict(corpus=name, block=place, bit=a, bytes=len(chunk)))
                total += len(chunk)
                place += 1
        assert h.hexdigest() == digest and total == int(size)
        print(name, place, total, flush=True)
    write("lengths.tsv", rows)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
