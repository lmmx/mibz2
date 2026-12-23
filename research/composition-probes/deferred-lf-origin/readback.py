"""Require the exact scheduled grid and intact binary and input identities."""

import csv
import json
import math
import re
import statistics as st
import sys
from itertools import product
from pathlib import Path

from reader import ARMS, CASES, COLUMNS, ROUNDS, plan, reference

PAIRS = [(a, b) for a in ("fused", "group", "group-lf") for b in ARMS if a != b] + [
    (a, "stock") for a in ARMS[1:5]
]


def load(d):
    assert __debug__
    ref = reference()
    builds = {}
    checks = (d / "checks.jsonl").read_text().splitlines()
    for (case, arm), raw in zip(product(CASES, ARMS), checks, strict=True):
        name, t, who, digest, *ids = json.loads(raw)
        assert case == (name, t) and who == arm and tuple(ids) == ref[name]
        assert re.fullmatch("[0-9a-f]{64}", digest)
        assert builds.setdefault(arm, digest) == digest
    assert len(set(builds.values())) == len(ARMS)
    frozen = dict(
        line.split()
        for line in Path(__file__).with_name("locked.sha256").read_text().splitlines()
    )
    assert builds == json.loads((d / "end.json").read_text()) == frozen
    full = {}
    with (d / "rows.tsv").open() as f:
        rows = csv.DictReader(f, delimiter="\t")
        assert rows.fieldnames == ["round", "input", "threads", "arm", *COLUMNS]
        for (r, name, t, arm), row in zip(plan(), rows, strict=True):
            assert [row[k] for k in rows.fieldnames[:4]] == [str(r), name, str(t), arm]
            assert not row.get(None)
            assert (int(row["out"]), row["hash"]) == ref[name][1:3]
            for k in COLUMNS[:4]:
                v = float(row[k])
                assert math.isfinite(v) and v > 0
                if r:
                    full.setdefault((name, t, arm, k), []).append(v)
    assert all(len(v) == ROUNDS for v in full.values())
    return full


def pair(x, y):
    z = [math.log(a / b) for a, b in zip(x, y, strict=True)]
    assert len(z) == 24
    avg = st.mean(z)
    d = 2.06865761 * st.stdev(z) / math.sqrt(24)
    return tuple(math.exp(v) for v in (avg, avg - d, avg + d))


def main(d):
    full = load(d)
    print("candidate base input t measure candidate_p50 base_p50 ratio lo hi wins")
    for a, b in PAIRS:
        for name, t in CASES:
            for metric in COLUMNS[:4]:
                x = full[name, t, a, metric]
                y = full[name, t, b, metric]
                wins = sum(p < q for p, q in zip(x, y))
                print(
                    a,
                    b,
                    name,
                    t,
                    metric,
                    f"{st.median(x):.6f}",
                    f"{st.median(y):.6f}",
                    *(f"{v:.5f}" for v in pair(x, y)),
                    wins,
                )


if __name__ == "__main__":
    main(Path(sys.argv[1]))
