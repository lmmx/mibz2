#!/usr/bin/env python3
"""Retain and recheck per-return counter profiles without any payloads or executables."""

import argparse
from contextlib import redirect_stdout
import csv
from hashlib import sha256
import io
from itertools import product
from pathlib import Path
import tarfile
import tempfile

import individual as counts
import local
import read_s
from stage import HERE

RESULT = HERE / "results-S"
ARCHIVE = RESULT / "paired.tar.xz"


def key(name, layout, arm):
    """The longer launch path is the reference for the generated cohorts."""
    folder = "restore" if name.startswith("density-") else "parts"
    return Path(folder) / f"{name}-{layout}-{arm}"


def members():
    """Map measurement artifacts to a closed set of safe archive names."""
    for suffix in ("before", "after", "after.1", "after.2", "after.3", "before.log", "after.log"):
        yield Path("toy") / suffix
    for name, layout, arm in product(counts.ITEMS, local.LAYOUTS, local.ARMS):
        size = {"wikidata": 232, "held-256": 193}.get(name, counts.density_cost.SIZES.get(name[-1]))
        assert size and size > 0
        label = f"{name}-{layout}-{arm}"
        data = Path("density" if name.startswith("density-") else ".")
        for file in ("ir", "trace"):
            yield data / "out" / f"count-{layout}-{arm}-{name}" / file
        for case in ["individual", "parts"] + (["restore"] if name.startswith("density-") else []):
            rel = Path(case) / label
            for file in ("output.sha", "ir", "trace"):
                yield rel / file
            if case != "individual":
                for i in range(1, size + 1):
                    yield rel / f"ir.{i}"


def pack(scratch, dest):
    """Compress in the declared order without local owner, permission or date metadata."""
    with tarfile.open(dest, "x:xz", preset=6) as tar:
        for name in members():
            blob = (scratch / name).read_bytes()
            member = tarfile.TarInfo(str(name))
            member.size = len(blob)
            tar.addfile(member, io.BytesIO(blob))


def unpack(archive, scratch, source):
    """Write only known regular files from the exact sequence. Verify each original if available."""
    n = 0
    with tarfile.open(archive, "r|xz") as tar:
        for name, member in zip(members(), tar, strict=True):
            assert member.isfile() and member.name == str(name) and member.size <= 1 << 20
            blob = tar.extractfile(member).read()
            if source:
                assert blob == (source / name).read_bytes()
            dst = scratch / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            with dst.open("xb") as f:
                f.write(blob)
            n += 1
    print(archive.name, sha256(archive.read_bytes()).hexdigest(), n, "members")


def check(root):
    """Rebuild every event column from parts, retaining the original aggregate discrepancy."""
    counts.toy(root)
    tab = list(csv.DictReader((RESULT / "paired.tsv").read_text().splitlines(), delimiter="\t"))
    assert len(tab) == 1050
    for name, layout in product(counts.ITEMS, local.LAYOUTS):
        rows = [r for r in tab if (r["input"], r["layout"]) == (name, layout)]
        n = len(rows)
        for arm in local.ARMS:
            label = f"{name}-{layout}-{arm}"
            data = root / "density" if name.startswith("density-") else root
            orig = data / "out" / f"count-{layout}-{arm}-{name}"
            alt = root / "individual" / label
            with redirect_stdout(io.StringIO()):
                initial, other = [read_s.counters(path, arm, n) for path in (orig, alt)]
            digest = (alt / "output.sha").read_text().strip()
            original_cmd = counts.activity(orig)[0]
            short_cmd = counts.activity(alt)[0]
            seq, total = counts.reconcile(root / "parts" / label, arm, n, short_cmd, digest)
            assert total == other
            if name.startswith("density-"):
                seq, total = counts.reconcile(
                    root / key(name, layout, arm), arm, n, original_cmd, digest
                )
            for x, y in zip(initial, total, strict=True):
                assert counts.delta(x, y) == (0, 0, int(label == "wikidata-jcc32-s"), 0, 0)
            for row, (events, recovery) in zip(rows, seq, strict=True):
                for field in read_s.EVENTS:
                    assert events[field] == int(row[arm + "_" + field])
                    target = int(row["recovery_" + field]) if arm == "s" else 0
                    assert recovery[field] == target
        print("events", name, layout, n, "matched")


def main():
    """Pass --pack to build and check a new unused file path."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--pack", type=Path, metavar="SCRATCH")
    parser.add_argument("--archive", type=Path, default=ARCHIVE)
    args = parser.parse_args()
    assert __debug__
    if args.pack:
        pack(args.pack, args.archive)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        unpack(args.archive, root, args.pack)
        check(root)


if __name__ == "__main__":
    main()
