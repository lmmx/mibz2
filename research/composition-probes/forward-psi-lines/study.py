"""Measure the marginals separately from the matched fresh-reader panel."""

import csv
from pathlib import Path
import subprocess as sp
import sys

from oracle import source

TRAIN = ("text", "wiki", "pattern")


def census(root, where):
    """Write counts from a separate stock reader, retaining no diagnostic timings."""
    with (where / "counts.tsv").open("x") as f:
        w = csv.writer(f, delimiter="\t", lineterminator="\n")
        w.writerow("input rows records primary tiles cells groups exits span tt".split())
        for name in TRAIN:
            ref = root / "data" / (name + ".out")
            process = sp.run(
                [root / "census-clock", ref.with_suffix(".bz2"), "0", str(ref.stat().st_size), ref],
                capture_output=True,
                text=True,
            )
            if process.returncode:
                print(process.stderr[-1300:])
                process.check_returncode()
            lines = [line.split() for line in process.stderr.splitlines()]
            assert lines and len(lines) % 2 == 0
            for h, b in zip(lines[::2], lines[1::2], strict=True):
                assert h[0] == "H" and b[0] == "B" and h[1:4] == b[1:4]
                assert len(h) == 9 and len(b) == 12
                w.writerow([name, *h[1:], b[8]])
            print(name, len(lines) // 2, "structural observations", flush=True)


def pairs(root, where, variant):
    """Call the same pinned process and timing parser at the same fixed affinity."""
    run = source("stages").run
    with (
        (where / (variant + ".tsv")).open("x") as f,
        (where / (variant + "-blocks.tsv")).open("x") as g,
    ):
        whole = csv.writer(f, delimiter="\t", lineterminator="\n")
        blocks = csv.writer(g, delimiter="\t", lineterminator="\n")
        header = "input round position arm "
        whole.writerow((header + "wall threads bytes ticks faults rss c e cw ew").split())
        blocks.writerow((header + "rows records primary c e cw ew tt other seg out").split())
        for name in TRAIN:
            prior = None
            for i in range(5):
                order = [variant, "base"] if i % 2 else ["base", variant]
                for pos, arm in enumerate(order):
                    values, entries = run(root, name, arm)
                    keys = [r[:3] for r in entries]
                    if prior is None:
                        prior = keys
                    assert keys == prior
                    prefix = [name, i, pos, arm]
                    totals = [sum(r[j] for r in entries) for j in range(3, 7)]
                    whole.writerow([*prefix, *values, *totals])
                    blocks.writerows([*prefix, *r] for r in entries)
                    f.flush()
                    g.flush()
                    print(*prefix, len(entries), flush=True)


if __name__ == "__main__":
    folder, out = (Path(arg).resolve() for arg in sys.argv[1:3])
    if sys.argv[3] == "counts":
        census(folder, out)
    else:
        pairs(folder, out, sys.argv[3])
