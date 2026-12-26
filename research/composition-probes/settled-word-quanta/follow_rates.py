"""F33b. What does a sample from the first, last or largest source band buy?"""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from decline_census import DEV
from follow_census import ROOT, grouped
from follow_control import sample
from lab import FLAGS
from ordered_groups import plain
from spill_census import records

LOCATIONS = {"first": 4, "middle": 7, "last": 10}
BANDS = ("first", "last", "biggest")


def choose(table, n):
    c = table[:, 0]
    ids = np.arange(len(table))
    assert c.max() < n
    start = np.full(n, len(c), dtype=np.int64)
    last = np.full(n, -1, dtype=np.int64)
    size = np.zeros(n, dtype=np.int64)
    np.minimum.at(start, c, ids)
    np.maximum.at(last, c, ids)
    np.maximum.at(size, c, table[:, 2])
    big = np.full(n, len(c), dtype=np.int64)
    eligible = table[:, 2] == size[c]
    np.minimum.at(big, c[eligible], ids[eligible])
    assert last[256:].min() >= 0
    assert np.all((start <= last) == (size > 0))
    assert np.array_equal(table[big[256:], 2], size[256:])
    return {"first": start, "last": last, "biggest": big}


def disjoint(indices):
    # Original start points only, preserving the first of each adjacent pair.
    # A page-final index cannot be one of these starts.
    if not len(indices):
        return indices
    i = np.arange(len(indices))
    gap = np.r_[True, np.diff(indices) > 1]
    start = np.maximum.accumulate(np.where(gap, i, 0))
    return indices[(i - start) % 2 == 0]


def one(t, r, table):
    c = t.codes
    w = t.widths
    n = w.size
    a = grouped(t, r)
    pages = t.sizes.cumsum()
    end = pages[np.searchsorted(pages, a, side="right")]
    ring = choose(table, n)
    available = a[a + 1 < end]
    idx = c[available]
    raw = idx < t.original
    active = (w[idx] < 128) & raw
    before = available[active]
    src = c[before]
    after = c[before + 1]
    cap = 128 - w[src]
    count = np.bincount(c, minlength=n)
    raw_code = np.flatnonzero((w > 16) & (w < 128) & (np.arange(n) < t.original))
    reported = {}
    q = Counter(
        programs=1,
        grouped=a.size,
        in_page=available.size,
        leaders=len(before),
        possible=(w[after] <= cap).sum(),
        source_ids=len(raw_code),
        live_source_ids=(count[raw_code] > 0).sum(),
        ordinary=(w[after] <= 16).sum(),
        long=(w[after] > 16).sum(),
        long_fit=((w[after] > 16) & (w[after] <= cap)).sum(),
    )
    for kind, indices in ring.items():
        assigned = indices[raw_code]
        for loc, col in LOCATIONS.items():
            guess = table[indices[src], col]
            ok = (guess == after) & (w[after] <= cap) & (w[after] > 0)
            second = disjoint(before[ok])
            assert np.all(np.diff(second) >= 2)
            absorbed = c[second + 1]
            n2 = w[absorbed]
            assert np.all(n2 > 0) and np.all(n2 + w[c[second]] <= 128)
            # The sample is free only in this capacity census. Quote
            # all target widths, including those that are never reached.
            expected = table[assigned, col]
            cand = (w[expected] + w[raw_code] <= 128) & (w[expected] > 0)
            pred = w[expected][cand]
            s = Counter(
                match=ok.sum(),
                short=(ok & (w[after] <= 16)).sum(),
                long=(ok & (w[after] > 16)).sum(),
                used=len(second),
                used_bytes=n2.sum(),
                used_long=(n2 > 16).sum(),
                used_literal=(absorbed < 256).sum(),
                skip_head=np.isin(second + 1, a).sum(),
                repeated=(count[c[second]] > 1).sum(),
                candidates=cand.sum(),
                lookup_long=(w[expected] > 16).sum(),
                long_targets=(pred > 16).sum(),
                install_bytes=pred.sum(),
                width_sum=w[c[second]].sum(),
                hints=assigned.size,
                sample_agrees=(
                    (table[assigned, 4] == table[assigned, 7])
                    & (table[assigned, 4] == table[assigned, 10])
                ).sum(),
            )
            assert s["used"] <= s["match"] <= q["possible"] and s["long"] <= q["long_fit"]
            assert s["skip_head"] <= s["used_long"]
            reported[kind + "-" + loc] = s
    return q, reported


def census(split, l):
    corpus = "wikidata" if split in ("train", "held") else split
    population = Counter()
    result = {}
    for t, r in records(split, l):
        if r["emit"]:
            table = sample(corpus, l, t.row["open"])
            q, z = one(t, r, table.astype(np.int64))
            population.update(q)
            for k, v in z.items():
                result.setdefault(k, Counter()).update(v)
    ceiling = json.loads((ROOT / f"followers-{split}.json").read_bytes())
    assert population["grouped"] == ceiling["population"]["grouped"]
    assert population["possible"] <= ceiling["medium_head"]["available"]
    assert all(v["match"] <= ceiling["medium_head"]["one"] for v in result.values())
    return dict(
        population=plain(population),
        budget=ceiling["medium_head"]["one"],
        samples={k: plain(v) for k, v in result.items()},
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    for split in args.split:
        results = [census(split, l) for l in args.layout]
        assert all(r == results[0] for r in results)
        row = results[0]
        print(split, row["population"], row["budget"], flush=True)
        for k, v in row["samples"].items():
            print(
                k,
                *(
                    v[z]
                    for z in (
                        "match",
                        "long",
                        "used",
                        "used_long",
                        "skip_head",
                        "candidates",
                        "install_bytes",
                    )
                ),
                flush=True,
            )
        if set(args.layout) == set(FLAGS):
            (ROOT / f"sample-rates-{split}.json").write_text(
                json.dumps(row, indent=1, sort_keys=True) + "\n"
            )
