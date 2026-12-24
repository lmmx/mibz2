"""Audit the held-out units by decoded bytes, independent of the BWT traversals."""
from collections import Counter, defaultdict
import csv
from hashlib import sha256
from pathlib import Path
import sys

from weights import rows

RAW = {
    "wiki": "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf",
    "tail": "a9a8837f9cf04e1e07ee0dbc23c545ae067c665f01b544862c951c2ded762ad8",
}


def lengths():
    count = 0
    with Path("../../cost-map/results/block-costs.tsv").open() as f:
        for i, r in enumerate(csv.DictReader(f, delimiter="\t")):
            assert int(r["block"]) == i
            label = "other"
            if int(r["is_open"]):
                count += 1
                label = "train" if count <= 117 else "held"
            yield "wiki", label, i, int(r["out_bytes"])
    assert count == 233
    for r in rows("distinct"):
        if r["t"] == 1:
            yield "tail", "distinct", r["id"], r["bytes"]


def build(primary, suffix):
    print("input\tsplit\tid\tbytes\tsha256")
    for name, path in (("wiki", primary), ("tail", suffix)):
        h = sha256()
        with open(path, "rb") as f:
            for source, group, i, size in lengths():
                if source == name:
                    fragment = f.read(size)
                    assert len(fragment) == size
                    h.update(fragment)
                    print(source, group, i, size, sha256(fragment).hexdigest(), sep="\t")
            assert not f.read(1)
        assert h.hexdigest() == RAW[name]


def check():
    by_digest = defaultdict(list)
    counts = Counter()
    with Path("data/blocks.tsv").open() as f:
        for r, key in zip(csv.DictReader(f, delimiter="\t"), lengths(), strict=True):
            assert (r["input"], r["split"], int(r["id"]), int(r["bytes"])) == key
            assert len(bytes.fromhex(r["sha256"])) == 32
            by_digest[r["sha256"]].append(key)
            counts[key[1]] += 1
    assert counts == {"other": 198, "train": 117, "held": 116, "distinct": 256}
    print("decoded blocks", sum(counts.values()), "distinct digests", len(by_digest))
    for group in by_digest.values():
        if len(group) > 1:
            sizes = {item[3] for item in group}
            assert len(sizes) == 1
            print("repeat", group[0][3], "bytes", *(f"{s}/{i}" for _, s, i, _ in group))


if __name__ == "__main__":
    if len(sys.argv) == 3:
        build(*sys.argv[1:])
    elif len(sys.argv) == 1:
        check()
    else:
        raise SystemExit("panels.py [wiki.raw tail.raw]")
