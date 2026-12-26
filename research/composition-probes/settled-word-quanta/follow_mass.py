"""F34. Project full-page, seal, lookup, assignment and miss exposures."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import numpy as np
from follow_census import ROOT as PRE
from follow_control import sample
from follow_options import rules
from follow_rates import LOCATIONS, choose
from follow_reference import issues
from follow_walk import Page
from lab import FLAGS
from ordered_groups import plain
from spill_census import records

ROOT = PRE.parent / "f34"


@cache
def shapes():
    return {
        l: d["paths"]
        for l, d in json.loads((PRE.parent / "f21/routes-train.json").read_bytes()).items()
    }


def transitions(v):
    return int(np.count_nonzero(v[1:] != v[:-1]))


def temp(c):
    return "l1" if c * 4 <= 32768 else "l2" if c * 4 <= 262144 else "l3"


def source(t, r, table):
    w = t.widths
    raw = t.original
    assert w[256:raw].min(initial=17) > 1
    long = np.flatnonzero((w > 16) & (np.arange(w.size) < raw))
    c = table[: len(table) - r["edit_words"], 0]
    visits = np.count_nonzero(w[c] > 16)
    assert len(long) <= visits and r["direct_seal"] and r["emit"] == r["prepare"]
    return Counter(
        programs=1,
        active=r["emit"],
        output=t.row["program_bytes"],
        long_bands=visits,
        attempted=len(long),
        medium=np.count_nonzero(w[long] < 128),
        attempted_more=visits - len(long),
        seal_changes=transitions(w[long] < 128),
    )


def assign(p, table, indices, f):
    # All new sample choices exist before committing even the first
    # destination head. Model ID equality only for nonempty targets.
    w = p.w
    available = (w > 16) & (w < f.cap) & (np.arange(w.size) < p.raw)
    raw = np.flatnonzero(available)
    ar = indices[f.band]
    rows = table[ar[raw]]
    active = rows[:, 2] >= f.cut
    code = raw[active]
    rec = rows[active]
    col = LOCATIONS[f.loc]
    first = rec[:, col]
    second = rec[:, col + 1]
    n = p.w[first]
    fits = (n > 0) & (n + w[code] <= f.cap)
    if f.target == "full":
        fits &= (n <= 16) & (w[code] + 16 <= f.cap)
    elif f.target == "literal":
        fits &= first < 256
    elif f.target == "short":
        fits &= n <= 16
    elif f.target == "long":
        fits &= n > 16
    else:
        assert f.target == "all"
    target = np.full(w.size, -1, dtype=np.int64)
    other = target.copy()
    extra = np.zeros(len(code), dtype=bool)
    if f.number == 2:
        n2 = p.w[second]
        extra = fits & (n2 > 0) & (w[code] + n + n2 <= f.cap)
        other[code[extra]] = second[extra]
        if not f.fallback:
            fits = extra
    target[code[fits]] = first[fits]
    ix = np.flatnonzero(target != -1)
    support = np.flatnonzero(other != -1)
    nsum = w[ix] + w[target[ix]]
    assert nsum.max(initial=0) <= f.cap
    assert np.all(w[support] + w[target[support]] + w[other[support]] <= f.cap)
    fill = np.r_[target[ix], other[support]]
    widths = w[fill]
    t = Counter(
        tested=raw.size,
        sample_rows=len(code),
        follower_lookups=2 * len(code),
        lookup_more=len(code) if f.number == 2 else 0,
        first_probe_long=(n > 16).sum(),
        next_probe_long=(w[second] > 16).sum() if f.number == 2 else 0,
        candidate_count=len(ix),
        candidate_pairs=len(support),
        candidate_bytes=widths.sum(),
        pieces=len(fill),
        long_pieces=(widths > 16).sum(),
        short_pieces=(widths <= 16).sum(),
        fan_changes=transitions(active),
        fit_changes=transitions(fits),
        lookup_changes=transitions(n > 16),
        second_changes=transitions(extra),
        payload_changes=transitions(widths > 16),
        peak_records=p.r["made_heads"] + p.r["unused_heads"],
        made=p.r["made_heads"],
        holes=p.r["unused_heads"],
        lower=p.r["made_heads"] - p.r["final_words"],
    )
    t["samples_" + temp(len(p.c))] = t["follower_lookups"] + t["lookup_more"]
    return target, other, t


def predict(p, table, indices, f):
    first, second, q = assign(p, table, indices, f)
    rows = p.code
    a = p.lng
    lim = len(p.c) - 1
    hits = (p.after > 0) & (first[rows] == p.c[(a + 1).clip(max=lim)])
    k = hits.astype(np.int64)
    if f.number == 2:
        full = hits & (p.after >= 2) & (second[rows] == p.c[(a + 2).clip(max=lim)])
        k = full.astype(np.int64) * (1 if f.fallback else 2) + (k if f.fallback else 0)
    if f.no_last:
        cursor = 0
        origins = p.left[np.searchsorted(p.page, p.lng, side="right")]
        for i, (j, s, inc) in enumerate(zip(a.tolist(), origins.tolist(), k.tolist(), strict=True)):
            if j < cursor:
                k[i] = 0
                continue
            cursor = max(cursor, s)
            if (j - cursor) % 8 == 7:
                k[i] = 0
            cursor = j + 1 + int(k[i])
    return k, first, q


@cache
def residue(stride):
    start = (np.arange(64)[:, None] * stride + np.array((0, 16, 32, 48))[None, :]) % 64
    split = sum(((start + v) % 64 > 32).astype(np.int64) for v in (0, 32, 64, 96))
    lines = 1 + (start + stride - 1) // 64
    return split.sum(axis=1), lines.sum(axis=1)


def layout(index, stride):
    a, b = residue(130)
    c, d = residue(stride)
    return Counter(
        split4=max(0, (c - a)[index % 64].sum()), line4=max(0, (d - b)[index % 64].sum())
    )


def work(p, table, indices, f, ctrl, order):
    k, first, q = predict(p, table, indices, f)
    after = p.simulate(k)
    j = after.direct
    raw = p.code[j]
    n = p.w[raw]
    present = first[raw] >= 0
    short = n <= 128
    medium = short.sum()
    assert np.all(~present | short)
    hit = after.sizes != 0
    assert np.all(~hit | present)
    q.update(
        probes=medium,
        provisions=present.sum(),
        novalue=medium - present.sum(),
        boundary=np.sum(short & (p.after[j] < f.number)),
        final_test=np.sum(short & (p.after[j] == 0)),
        taken=hit.sum(),
        key_changes=transitions(present),
        changed=transitions(hit[short]),
        trial_changes=transitions(hit[present]),
        medium_end=after.stats["exit7"],
        last_possible=np.sum(short & (p.after[j] < 2)),
        continuations=(~short).sum(),
        available_raw=(p.after[j] >= f.number).sum(),
        cold_cases=int(not np.any(present)),
    )
    if f.no_last:
        assert f.number == 1
    if f.key == "Index":
        assert q["taken"] == after.stats["fused"]
    r = ctrl.stats
    b = after.stats
    for key in ("exact_calls", "exact_short", "exact_long"):
        q[key + "_extra"] = max(0, b[key] - r[key])
    q.update(layout(order[raw], f.stride))
    assert all(order[x] >= 0 for x in raw[:10]) and np.all(order[raw] < q["peak_records"])
    q["peak_bytes"] = q["peak_records"] * f.extra
    return q, after


def note(q, r):
    peak = max(q["peak_bytes"], r["peak_bytes"])
    q.update(r)
    q["peak_bytes"] = peak


def policy(f):
    return f.cut, f.band, f.loc, f.target, f.cap, f.number, f.fallback, f.no_last, f.stride, f.extra


def aggregates(split, l, options):
    corpus = "wikidata" if split in ("train", "held") else split
    by = {}
    for f in options:
        by.setdefault(policy(f), f)
    counts = {key: Counter() for key in by}
    q = {key: Counter() for key in by}
    paths = {key: Counter() for key in by}
    pre = Counter()
    ctl = Counter()
    ordinary = Counter()
    for t, r in records(split, l):
        table = sample(corpus, l, t.row["open"]).astype(np.int64)
        pre.update(source(t, r, table))
        if not r["emit"]:
            continue
        p = Page(t, r)
        indices = choose(table, len(p.w))
        order = np.cumsum((p.w > 16) | (np.arange(p.w.size) >= p.raw)) - 1
        control = p.control()
        ctl.update(control.stats)
        ordinary.update(control.routes)
        for key, f in by.items():
            a, v = work(p, table, indices, f, control, order)
            counts[key].update(v.stats)
            paths[key].update(v.routes)
            note(q[key], a)

    def clean(c):
        return {k: int(v) for k, v in c.items() if v}

    def book(r, v):
        return dict(
            stats=plain(r), mix=clean(v), issues={x: issues(y, v) for x, y in shapes().items()}
        )

    master = book(ctl, ordinary)
    parent = (
        json.loads((PRE / f"walk-{split}.json").read_bytes())
        if (PRE / f"walk-{split}.json").exists()
        else None
    )
    if parent:
        assert parent["0"]["cost"] == master["issues"] and ordinary == Counter(
            parent["0"]["histogram"]
        )
    output = {}
    for f in options:
        k = policy(f)
        d = book(counts[k], paths[k])
        c = q[k].copy()
        assert c["taken"] == counts[k]["fused"]
        if parent and f.key in ("Index", "Two"):
            old = parent[str(f.number)]
            assert old["cost"] == d["issues"] and paths[k] == Counter(old["histogram"])
            assert all(old["counts"][m] == v for m, v in counts[k].items())
        output[f.key] = dict(meta=plain(c), **d)
    return dict(source=plain(pre), parent=master, options=output)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=("train", "held", "c07", "c06"), default=["train"])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--ids", nargs="+")
    args = p.parse_args()
    ROOT.mkdir(exist_ok=True)
    for split in args.split:
        take = args.ids or (
            None
            if split == "train"
            else json.loads((ROOT / "choice.json").read_bytes())["selected"]
        )
        options = [f for f in rules() if not take or f.key in take]
        receipts = []
        for l in args.layout:
            z = aggregates(split, l, options)
            print(split, l, len(options), z["source"], flush=True)
            receipts.append(z)
        assert all(z == receipts[0] for z in receipts)
        if not args.ids and set(args.layout) == set(FLAGS):
            (ROOT / f"events-{split}.json").write_text(
                json.dumps(receipts[0], sort_keys=True, separators=(",", ":")) + "\n"
            )
