"""Check decoded block identity, independent of the BWT representation and block number."""

import hashlib
import sys
from pathlib import Path

from model import read
from physical import DATA
from timing import write


def main(root):
    sizes = read("lengths.tsv")
    hashes = {}
    rows = []
    for line in (DATA / "inputs.tsv").read_text().splitlines():
        name, _, n, sha = line.split()
        if not name.startswith("wikidata"):
            continue
        h = hashlib.sha256()
        hashes[name] = []
        with (root / name).open("rb") as f:
            for r in sizes:
                if r["corpus"] != name:
                    continue
                block = f.read(int(r["bytes"]))
                assert len(block) == int(r["bytes"])
                h.update(block)
                digest = hashlib.sha256(block).hexdigest()
                hashes[name].append(digest)
                if name != "wikidata-x4":
                    rows.append(dict(**r, sha256=digest))
            assert not f.read(1) and f.tell() == int(n) and h.hexdigest() == sha
    assert hashes["wikidata-x4"] == hashes["wikidata"] * 4
    write("distinct.tsv", rows)
    check(rows)


def check(rows):
    ranks = {(r["case"], r["place"]) for r in read("graphs.tsv") if r["layout"] == "D"}
    x = {r["sha256"] for r in rows if r["corpus"] == "wikidata"}
    y = [r for r in rows if r["corpus"] == "wikidata-h06"]
    b = {r["sha256"] for r in y}
    z = {r["sha256"] for r in y if (r["corpus"], r["block"]) in ranks}
    assert len(z) == 136 and len(x) == 431 and len(b) == 142 and not (x & b)
    print(
        "Unique decoded blocks (x1, h06), common, unique h06 rank blocks outside x1",
        len(x),
        len(b),
        len(x & b),
        len(z - x),
    )


if __name__ == "__main__":
    main(Path(sys.argv[1]))
