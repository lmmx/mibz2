"""Run the shipped decoder, then cost replacements without building them."""

import csv
import json
import os
from pathlib import Path
from statistics import median
import subprocess as sp
import sys

scratch = Path(sys.argv[1])
out = Path(__file__).parent / "results"
names = ["text", "pattern", "wiki"]
if len(sys.argv) > 2:
    rows = [json.loads(row) for row in Path(sys.argv[2]).read_text().splitlines()]
    for name in ["text-x8", "pattern"]:
        for t in (6, 10):
            r = [x for x in rows if x["input"] == name and x["threads"] == t and x["arm"] == "pool"]
            print(name, t, len(r), median(x["cpu"] for x in r), median(x["wall"] for x in r))
    with (out / "ceiling.tsv").open("w") as f:
        print("input round arm wall_ns threads bytes ticks faults rss_kib", file=f)
        for i in range(5):
            for name in names:
                for arm in ["base", "oracle"][:: 1 - 2 * (i % 2)]:
                    ref = scratch / "data" / (name + ".out")
                    run = sp.run(
                        [scratch / arm, ref.with_suffix(".bz2"), "0", str(ref.stat().st_size), ref],
                        capture_output=True,
                        text=True,
                        check=True,
                    )
                    print(name, i, arm, run.stdout.strip(), file=f, flush=True)
                    if arm == "oracle":
                        (out / f"{name}-{i}.blocks").write_text(run.stderr)
    raw = scratch / "trace.bin"
    raw.unlink(missing_ok=True)
    ref = scratch / "data/pattern.out"
    sp.run(
        [scratch / "oracle", ref.with_suffix(".bz2"), "0", str(ref.stat().st_size), ref],
        env=dict(os.environ, DUMP_LF=str(raw)),
        stderr=sp.DEVNULL,
        check=True,
    )
    with raw.open("rb") as f, (out / "witness.tsv").open("w") as g:
        sp.run([scratch / "witness"], stdin=f, stdout=g, check=True)

for name in names:
    blocks = [
        [
            list(map(int, r.split()[1:]))
            for r in (out / f"{name}-{i}.blocks").read_text().splitlines()
        ]
        for i in range(5)
    ]
    assert all([b[:4] for b in stream] == [b[:4] for b in blocks[0]] for stream in blocks)
    n, records, _, padded, c, e, copy = [
        median(sum(b[k] for b in stream) for stream in blocks) for k in range(7)
    ]
    with (out / "ceiling.tsv").open() as f:
        t = median(
            int(r["wall_ns"])
            for r in csv.DictReader(f, delimiter=" ")
            if r["input"] == name and r["arm"] == "base"
        )
    print(
        name,
        len(blocks[0]),
        n,
        records,
        "T C E copy budget_ms",
        *(round(x / 1e6, 3) for x in (t, c, e, copy, c + e - 0.05 * t)),
    )
    if not n:
        continue
    if name == "pattern":
        rows = [
            list(map(int, line.split()))
            for line in (out / "witness.tsv").read_text().splitlines()[1:]
        ]
        steps = sum(row[3] for row in rows)
        print(
            "skipped",
            1 - steps / n,
            "steps",
            steps,
            "cost_ms",
            (50 * records + 100 * steps + copy) / 1e6,
        )
    else:
        print("table cut", 1 - (padded * 2.5 + len(blocks[0]) * (4096 + 4096 + 32)) / (n * 4))
        if name == "text":
            saving = 360 * (1 - 0.2273 / 0.6489) - (0.5 * c + n + copy) / 1e6
            print("stress room ms", saving, "fraction", saving / 660)
