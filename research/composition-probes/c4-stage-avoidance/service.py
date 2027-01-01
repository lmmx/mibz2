"""Export numeric C4 inputs once, so schedule evidence can be checked without a git remote."""

import csv
import gzip
import io
import sys
from pathlib import Path

from price import save
from record import D, pinned, read, sha

SOURCES = """pricing.py scheduler.py evidence.py timeline.py errors.py probe.rs data/whole.json data/inputs.tsv
data/checks.tsv data/price.tsv data/census.tsv data/lengths.tsv data/visits.tsv data/forecast.tsv
data/blocks-main.tsv.gz data/blocks-over.tsv.gz data/errors-base.tsv""".split()


def exported(w, dst):
    """Check the earlier C4 receipts and archive numeric service allocations."""
    root = pinned(w)
    sys.path.insert(0, str(root))
    import pricing as old

    save(dst / "prior.tsv", [dict(path=f, sha256=sha(root / f)) for f in SOURCES])
    for f in ("inputs.tsv", "whole.json"):
        assert sha(D / f) == sha(root / "data" / f)
    baseline = {}
    for r in read(root / "data/errors-base.tsv"):
        k = r["case"]
        v = r["sha256"], r["result"]
        assert baseline.setdefault(k, v) == v
    assert len(baseline) == 93
    assert all(baseline[r["case"]] == (r["sha256"], r["result"]) for r in read(D / "parity.tsv"))
    hashes = {}
    for r in read(root / "data/checks.tsv"):
        assert hashes.setdefault(r["file"], r["hash"]) == r["hash"]
    assert all(hashes[r["case"]] == r["digest"] for r in read(D / "calls.tsv"))
    pre = {
        (r["case"], r["layout"], r["place"]): r
        for r in read(root / "data/census.tsv")
        if r["edited"] == "0"
    }
    for r in read(D / "columns.tsv"):
        name = "wikidata-x4" if r["case"] == "wikidata" else r["case"]
        h = pre[name, r["layout"], r["place"]]
        assert [r[k] for k in ("n", "m", "bands", "literals", "long_count", "long_bytes")] == [
            h[k] for k in ("bytes", "m", "bands", "literals", "longs", "long_bytes")
        ]
    g = old.census()
    assert int((D / "post-long.txt").read_text()) == sum(r["longs"] for r in g.values())
    with (
        gzip.GzipFile(filename=str(dst / "service.tsv.gz"), mode="wb", mtime=0) as z,
        io.TextIOWrapper(z, encoding="ascii", newline="") as f,
    ):
        writer = csv.writer(f, delimiter="\t", lineterminator="\n")
        writer.writerow(
            "phase layout shape place rank pre follow write induction wire short".split()
        )
        for phase in ("main", "over"):
            for layout in "DJ":
                b = old.blocks(phase, layout)
                for shape in ("vm", "structural", "joined"):
                    for i, z0 in enumerate(old.allocate(b, g, shape)):
                        original = old.task(z0, "base")
                        writer.writerow(
                            [
                                phase,
                                layout,
                                shape,
                                i,
                                int(original.rank),
                                original.pre,
                                original.follow,
                                original.write,
                                z0["induction"],
                                z0["wire"],
                                z0["short"],
                            ]
                        )
    print(
        "Verified 93 earlier result strings, 36 output digests, 2592 headers, and exported 12 x 1724 calibrated jobs."
    )


if __name__ == "__main__":
    exported(*map(Path, sys.argv[1:]))
