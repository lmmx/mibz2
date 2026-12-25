#!/usr/bin/env python3
"""Damaged input: this change and its base must give the same bytes and then the same error.

    python3 damaged.py BASE_EXE CHANGE_EXE WIKIDATA.bz2 RECORDS.bz2 TEXT.bz2

Each executable is `damaged.rs` built against that tree's library. RECORDS is any bzip2 file over
4 MiB (the registered run generated its own); TEXT is repeated four times. Cases are cut,
bit-flipped or padded, mostly within 300 kB of a 4 MiB chunk boundary, from a fixed seed.
"""

import concurrent.futures as cf
import hashlib
import random
import subprocess
import sys
import tempfile
from pathlib import Path

CHUNK = 4 << 20
CASES = 150


def run(exe, path):
    r = subprocess.run([exe, path, "3"], capture_output=True)
    return hashlib.sha256(r.stdout).hexdigest(), r.stderr, r.returncode


def case(i, sources):
    name = list(sources)[i % 3]
    data, kind = bytearray(sources[name]), i % 4
    near = CHUNK * random.randint(1, len(data) // CHUNK) + random.randint(-300000, 300000)
    near = max(5, min(len(data) - 1, near))
    if kind == 0:
        data = data[:near]
    elif kind == 1:
        data[near] ^= 1 << random.randrange(8)
    elif kind == 2:
        data += b"NOTBZ2"
    else:
        data[random.randrange(4, len(data))] ^= 1 << random.randrange(8)
    return i, name, kind, bytes(data)


def main(base, change, wikidata, records, text):
    random.seed(20261224)
    sources = {
        "wikidata": Path(wikidata).read_bytes(),
        "records": Path(records).read_bytes(),
        "text": Path(text).read_bytes() * 4,
    }
    errors = differences = 0
    with tempfile.TemporaryDirectory() as d, cf.ThreadPoolExecutor(2) as pool:

        def compare(c):
            i, name, kind, data = c
            path = Path(d) / f"{i}.bz2"
            path.write_bytes(data)
            a, b = run(base, path), run(change, path)
            path.unlink()
            return name, kind, a, b

        for name, kind, a, b in pool.map(compare, (case(i, sources) for i in range(CASES))):
            errors += bool(a[1])
            if a != b:
                differences += 1
                print(name, kind, a, b)
    print(f"cases {CASES} errors {errors} differences {differences}")
    return differences > 0


if __name__ == "__main__":
    sys.exit(main(*sys.argv[1:]))
