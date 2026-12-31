"""Paired geometric differences. Resample complete balanced pairs of rounds."""
import csv
from collections import defaultdict
from pathlib import Path
import sys

import numpy as np

from bench import design
from receipts import RES, table


def load(path, name):
    with path.open() as f:
        inputs = [line.split("\t")[0] for line in (RES/"inputs.tsv").read_text().splitlines()]
        expected = list(design(inputs))
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == 2*len(expected)
    groups = defaultdict(dict)
    for i, (key, rd, orientation) in enumerate(expected):
        a, b = rows[2*i:2*i+2]
        if orientation:
            a, b = b, a
        assert [a["arm"], b["arm"]] == ["base", name]
        for r in [a, b]:
            assert (r["layout"], r["corpus"], int(r["threads"])) == key
            assert (int(r["order"]), int(r["round"])) == (i, rd)
        assert a["out"] == b["out"] and a["hash"] == b["hash"]
        if rd >= 0:
            assert rd not in groups[key]
            groups[key][rd] = (a, b)
    return groups


def summary(groups):
    rng = np.random.default_rng(4219)
    rows = []
    for (layout, corpus, threads), cell in sorted(groups.items()):
        r = [cell[j] for j in range(len(cell))]
        for j in range(0, len(r), 2):
            assert r[j][0]["position"] != r[j+1][0]["position"]
        indices = rng.integers(0, len(r)//2, size=(20000, len(r)//2))
        for field, scale in [("wall", 1000), ("last_byte_s", 1000), ("cpu", 1000),
                             ("rss_kb", 1/1024), ("runq_s", 1000), ("sampler_s", 1000)]:
            v = scale * np.array([[float(a[field]), float(b[field])] for a, b in r])
            if np.any(v <= 0):
                continue
            delta = np.log(v[:, 1]/v[:, 0])
            boot = np.exp(delta.reshape(-1, 2).mean(axis=1)[indices].mean(axis=1))
            lo, hi = np.quantile(boot, [0.025, 0.975])
            stat = [*np.median(v, axis=0), np.exp(delta.mean()), lo, hi,
                    np.exp(delta[[j for j in range(len(r)) if r[j][0]["position"] == "0"]].mean()),
                    np.exp(delta[[j for j in range(len(r)) if r[j][0]["position"] == "1"]].mean())]
            rows.append([layout, corpus, threads, field, len(r), *(f"{s:.5f}" for s in stat)])
    return rows


if __name__ == "__main__":
    name = sys.argv[1]
    groups = load(RES / f"{name}-runs.tsv", name)
    table(f"{name}-summary.tsv", "layout corpus threads metric n base_median trial_median ratio lo hi AB BA",
          summary(groups))
