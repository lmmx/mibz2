"""F20. Predict every counter difference from the original ordered tape."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import batch
import numpy as np
from batch_counts import SPLITS
from control import TRAIN, rows
from direct_checks import SAME
from geometry import LIMIT, Trace
from group_work import table
from handoff import MODES, REF, ROOT, label
from lab import FLAGS, HOME, digest

EXTRA = (
    "frame_empty_final",
    "frame_tiles",
    "frame_fallback",
    "frame_fallback_marks",
    "frame_marks",
    "frame_compact",
    "frame_shift",
    "frame_unmarked",
)
INPUTS = ("wikidata", "c07", "c06", "c05", "c04", "c03", "c02", "wikidata-x4")
SAMPLES = (*SPLITS, "c02")


def change(t, r, arm):
    carry = arm == "Carry"
    end = t.ends
    schedule = np.array(list(t.tiles()))
    last = end[schedule - 1]
    first = np.r_[0, last[:-1]]
    size = last - first
    n = int(last[-1])
    final = int(size[-1] >= LIMIT)
    selected = np.flatnonzero(t.lengths > 128)
    tile = np.searchsorted(schedule, selected, side="right")
    bins = np.bincount(tile, minlength=len(size))
    marked = bins > 0
    assert n == t.row["crc_bytes"] and r["jump64"] == int(bins.sum())
    assert len(size) + final == r["tile_calls"] and np.count_nonzero(marked) == r["initial64"]
    assert (bins <= 510).all()
    # Empty calls include the final call after the last full tile.
    # For a zero-byte tile some entries may all be zero-width edits.
    empty = size == 0
    assert not np.any(empty & marked)
    eligible = (size <= 65535) & (n >= 65599) & ~empty
    use = eligible & (marked | carry)
    missed = ~use & ~empty
    unmarked = use & ~marked
    q = Counter(
        frame_empty_final=int(empty.sum()) + final,
        frame_tiles=int(use.sum()),
        frame_marks=int(bins[use].sum()),
        frame_shift=int(np.sum(use & (first + 65599 > n))),
        frame_unmarked=int(unmarked.sum()),
        frame_fallback=int(missed.sum()),
        frame_fallback_marks=int(bins[missed].sum()),
        frame_compact=int(arm == "Compact") * int(use.sum()),
    )
    assert q["frame_tiles"] + q["frame_empty_final"] + q["frame_fallback"] == r["tile_calls"]
    assert q["frame_marks"] + q["frame_fallback_marks"] == r["actions"]
    # The observer counts a full 8-product first step, plus the actual
    # one-product preconditioner, even when some lanes lower to constants.
    q["poly_mul"] += 8 * q["frame_compact"]
    if carry:
        # Each unmarked active tile was a stock CRC. Now it uses the
        # prefix (including a possible zero remainder) and all its groups.
        q["initial64"] += q["frame_unmarked"]
        complete = size[unmarked] // 64
        q["full64"] += int(complete.sum())
        retired = 8 * int(np.maximum(0, complete - 1).sum())
        was = int(marked.sum())
        now = 1 + int(missed.sum()) + int((missed & marked).sum())
        q["poly_mul"] += now - was + 8 * (q["initial64"] + q["full64"]) - retired
    return q


@cache
def facts(corpus):
    base = HOME / batch.label(REF, "aot", "D") / (corpus + ".tsv")
    orig = rows(corpus)
    old = table(base)
    expected = {}
    for a, b in zip(orig, old, strict=True):
        assert all(a[k] == b[k] for k in SAME)
        if not b["emit"]:
            continue
        t = Trace.read(a, corpus, "D")
        expected[a["i"]] = {arm: change(t, b, arm) for arm in MODES}
    return orig, old, expected


def project(split, arm):
    corpus = "wikidata" if split in ("train", "held") else split
    trace, old, expected = facts(corpus)
    scores = Counter()
    diff = Counter()
    old_work = Counter()
    for a, b in zip(trace, old, strict=True):
        if not a["open"] or (corpus == "wikidata" and (a["open"] <= TRAIN) != (split == "train")):
            continue
        e = b["emit"]
        if e:
            diff.update(expected[a["i"]][arm])
        old_work.update(b)
        scores.update(
            programs=1,
            active=e,
            baseline=a["crc_bytes"],
            baseline_mul=8 * a["crc_steps"],
            stock=(1 - e) * a["crc_bytes"],
            stock_mul=8 * (1 - e) * a["crc_steps"],
        )
    scores["read"] = scores["stock"] + old_work["output_read"]
    scores["mul_before"] = scores["stock_mul"] + old_work["poly_mul"]
    scores["mul"] = scores["mul_before"] + diff["poly_mul"]
    scores["initial"] = old_work["initial64"] + diff["initial64"]
    scores["jumps"] = old_work["jump64"]
    scores["regular"] = old_work["full64"] + diff["full64"]
    if split != "c02":
        other = json.loads((ROOT.parent / "f17/read.json").read_bytes())[split]
        for field in ("programs", "active", "baseline", "baseline_mul", "read", "jumps"):
            assert other[field] == scores[field]
        assert scores["mul_before"] == other["mul"]
    return dict(
        work=dict(scores),
        changes=dict(diff),
        read_saving=1 - scores["read"] / scores["baseline"],
        poly_saving=1 - scores["mul"] / scores["baseline_mul"],
        delta_poly=(scores["mul"] - scores["mul_before"]) / scores["mul_before"],
    )


def check(arm, pair, layout):
    folder = HOME / label(arm, pair, layout)
    old = HOME / batch.label(REF, pair, layout)
    exact = folder / "exact.txt"
    cases = folder / "cases.tsv"
    assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    manifest = dict(cases=digest(cases), exact=digest(exact), streams={})
    for key in INPUTS:
        f = folder / (key + ".tsv")
        prior = old / f.name
        source = "wikidata" if key == "wikidata-x4" else key
        data = table(f)
        ref = table(prior)
        trace, base, expected = facts(source)
        size = len(trace)
        assert digest(f) in exact.read_text()
        assert len(data) == len(ref) == size * (4 if key == "wikidata-x4" else 1)
        changed = Counter()
        for i, (a, b) in enumerate(zip(ref, data, strict=True)):
            assert a["i"] == b["i"] == i
            d = expected.get(i % size, {}).get(arm, Counter())
            assert a["emit"] == base[i % size]["emit"]
            assert d.keys() <= set(EXTRA) | {"initial64", "full64", "poly_mul"}
            for c in a.keys() | b.keys() | d.keys():
                assert b[c] == a[c] + d[c], (arm, pair, layout, key, i, c, a[c], b[c], d[c])
            changed.update(d)
        manifest["streams"][key] = dict(
            rows=len(data), ref=digest(prior), sha=digest(f), changes=dict(changed)
        )
    return manifest


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verify", action="store_true")
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=["aot", "portable"])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--split", nargs="+", choices=SAMPLES, default=list(SAMPLES))
    a = p.parse_args()
    results = {}
    for arm in a.arm:
        if a.verify:
            vals = [check(arm, pair, l) for pair in a.pair for l in a.layout]
            assert all(v == vals[0] for v in vals)
            results[arm] = vals[0]
        else:
            results[arm] = {sp: project(sp, arm) for sp in a.split}
    print(json.dumps(results, sort_keys=True, indent=2))
