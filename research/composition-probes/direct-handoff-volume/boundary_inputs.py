#!/usr/bin/env python3
"""Reconstruct all twelve archived input identities and ab checks from the independent bytes."""

import argparse
import bz2
import hashlib
from pathlib import Path
import subprocess as sp
import tempfile

from inputs import digest
from stage import HERE, ROOT


def chunks(path):
    with path.open("rb") as source:
        while block := source.read(1 << 20):
            yield block


def identity(name, hashes, source):
    ref_name = name
    if name == "wikidata-x8":
        h = hashlib.sha256()
        for _ in range(2):
            for part in chunks(ROOT / "corpora/wikidata-x4.bz2"):
                h.update(part)
        compressed = h.hexdigest()
    elif name.startswith("wikidata-b"):
        ref_name = "wikidata"
        pack = bz2.BZ2Compressor(int(name[-1]))
        h = hashlib.sha256()
        for part in chunks(source / "wikidata.raw"):
            h.update(pack.compress(part))
        h.update(pack.flush())
        compressed = h.hexdigest()
    else:
        compressed = source_table()[name][2]
    n, ab = hashes[ref_name]
    print(name, compressed, n, ab, flush=True)


def source_table():
    text = (HERE / "results-S/manifest.txt").read_text()
    return {row[0]: row[1:] for row in map(str.split, text.splitlines()[1:])}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scratch", type=Path)
    source = parser.parse_args().scratch.resolve() / "inputs"
    records = source_table()
    names = [
        "wikidata",
        "wikidata-x4",
        "wikidata-distinct",
        "text",
        "runs",
        "pattern",
        "records",
        "random",
    ]
    hashes = {}
    with tempfile.TemporaryDirectory(dir=source.parent) as d:
        ref = Path(d) / "ref"
        sp.run(["rustc", "--edition=2021", "-O", HERE / "i9/reference.rs", "-o", ref], check=True)
        for name in names:
            path = source / (name + ".raw")
            assert str(path.stat().st_size) == records[name][1]
            assert digest(path) == records[name][3]
            found, n, ab = sp.check_output([ref, path], text=True).split()
            assert name == found
            hashes[name] = n, ab
            identity(name, hashes, source)
        # Preserve the output hash's state across the two copies, including a partial last lane.
        path = Path(d) / "wikidata-x8.raw"
        with path.open("xb") as f:
            for _ in range(2):
                for part in chunks(source / "wikidata-x4.raw"):
                    f.write(part)
        name, n, ab = sp.check_output([ref, path], text=True).split()
        assert name == "wikidata-x8" and int(n) == 2 * int(hashes["wikidata-x4"][0])
        hashes[name] = n, ab
        identity(name, hashes, source)
    for level in [1, 2, 4]:
        identity(f"wikidata-b{level}", hashes, source)


if __name__ == "__main__":
    main()
