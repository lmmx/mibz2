"""F33c. Independent scalar walker for the first-band midpoint and the two-ID case."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from decline_census import DEV
from follow_census import ROOT
from follow_control import sample
from follow_rates import choose
from follow_walk import Page
from lab import FLAGS
from ordered_groups import plain
from page_routes import path_cost
from spill_census import records


def proposals(p, table, k):
    j = p.lng
    lead = p.code
    target = table[choose(table, len(p.w))["first"][lead], 7:9]
    ok = (lead < p.raw) & (p.after >= k)
    n = p.n[j].copy()
    for i in range(k):
        want = target[:, i]
        n += p.w[want]
        ok &= (p.w[want] > 0) & (p.c[(j + i + 1).clip(max=len(p.c) - 1)] == want)
    return ((n <= 128) & ok).astype(np.int64) * k


def slow(p, table, k, v):
    hints = {}
    for row in table.tolist():
        if 256 <= row[0] < p.raw:
            hints.setdefault(row[0], row[7 : 7 + k])
    c = p.c.tolist()
    w = p.n.tolist()
    pos = p.pos.tolist()
    heads = []
    marks = []
    tails = []
    take = []
    all_ends = []
    start = 0
    word = 0
    cur = 0
    limit = p.total - p.guard
    short = 0
    groups = 0
    for end in p.page.tolist():
        while end - cur >= 8 and p.total >= 65664 and word <= limit:
            while end - cur >= 8:
                for ix in range(8):
                    n = w[cur]
                    if n <= 16:
                        word += n
                        cur += 1
                        short += 1
                        continue
                    heads.append(cur)
                    if n > 128:
                        marks.append((word, c[cur], n))
                    use = hints.get(c[cur])
                    m = 0
                    if use and cur + k < end and c[cur + 1 : cur + 1 + k] == use:
                        widths = w[cur + 1 : cur + 1 + k]
                        if min(widths) > 0 and n + sum(widths) <= 128:
                            m = k
                    take.append(m)
                    for _ in range(1 + m):
                        word += w[cur]
                        cur += 1
                    break
                else:
                    groups += 1
                    continue
                break
        tails.append(cur)
        while cur < end:
            if w[cur] > 128:
                marks.append((word, c[cur], w[cur]))
            word += w[cur]
            cur += 1
        assert word == pos[end]
        all_ends.append(word)
        start = end
    assert start == cur == len(c) and word == p.total
    assert np.array_equal(heads, p.lng[v.direct]) and np.array_equal(take, v.sizes)
    assert np.array_equal(tails, v.tail_start)
    assert short == v.stats["group_short"] and groups == v.stats["groups"]
    assert marks == [(pos[i], c[i], w[i]) for i in p.marks.tolist()]
    assert np.array_equal(all_ends, p.pos[p.page])


def issues(paths, counts):
    cost = 0
    for tag, n in counts.items():
        if not n:
            continue
        # If a preceding pair ends exactly at a page boundary,
        # use the larger existing terminal exit as the parent.
        if tag not in paths and tag.endswith("/0/empty"):
            assert tag in ("exit5/0/empty", "exit6/0/empty")
            tag = "exit7/0/empty"
        cost += n * path_cost(paths, tag)
    return cost


def corpus(split, l):
    data = "wikidata" if split in ("train", "held") else split
    q = {k: Counter() for k in range(3)}
    paths = {k: Counter() for k in range(3)}
    for t, r in records(split, l):
        if not r["emit"]:
            continue
        p = Page(t, r)
        ctl = p.control()
        table = sample(data, l, t.row["open"])
        for k in q:
            if k:
                x = p.simulate(proposals(p, table, k))
                slow(p, table, k, x)
            else:
                x = ctl
            paths[k].update(x.routes)
            q[k].update(x.stats)
            q[k].update(
                programs=1,
                actual_changed=int(
                    any(
                        x.stats[z] != ctl.stats[z]
                        for z in ("exact_short", "exact_long", "exact_calls")
                    )
                ),
            )
    if split in ("train", "held"):
        assert paths[0] == Counter(
            json.loads((ROOT.parent / f"f21/mix-{split}.json").read_bytes())["counts"]
        )
    out = {}
    for k in q:
        a = {}
        for layout in FLAGS:
            report = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[layout]
            a[layout] = issues(report["paths"], paths[k])
        out[str(k)] = dict(counts=plain(q[k]), histogram=plain(paths[k]), cost=a)
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    for s in args.split:
        results = [corpus(s, l) for l in args.layout]
        a = results[0]
        assert all(r == a for r in results)
        if set(args.layout) == set(FLAGS):
            (ROOT / f"walk-{s}.json").write_text(json.dumps(a, indent=1, sort_keys=True) + "\n")
        for k, z in a.items():
            q = z["counts"]
            print(
                s,
                k,
                *(
                    q[tag]
                    for tag in (
                        "head_read",
                        "fused",
                        "fused_long",
                        "fused_short",
                        "exact_calls",
                        "actual_changed",
                    )
                ),
                *[
                    round((a["0"]["cost"][l] - z["cost"][l]) / a["0"]["counts"]["head_read"], 5)
                    for l in FLAGS
                ],
                flush=True,
            )
