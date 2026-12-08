"""Exact band birth/death accounting for the pinned journal phase policy."""

from __future__ import annotations

import argparse
import collections
import contextlib
import io
import json
from pathlib import Path
import random
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL))
with contextlib.redirect_stdout(io.StringIO()):
    import phase_rounds as ph
    import observable_recompression_check as oc
    import recompression_check as rc
    from binary_family_check import Lk
    from minimal_stratum_chain_check import family, perm_of


def verify_original(rows, f, obs, perm, labels, mode):
    """Walk original arrows, independent of the incremental induce operation."""
    alive = set(rows)
    assert set(f) == alive == set(f.values())
    assert len(rows) == len(set(rows))
    for x in rows:
        y = perm[x]
        word = [labels[x]]
        while y not in alive:
            word.append(labels[y])
            y = perm[y]
            assert len(word) <= len(perm)
        assert f[x] == y
        assert obs[x] == (len(word) if mode == "height" else tuple(word))
    x = rows[0]
    visited = {x}
    while f[x] != rows[0]:
        x = f[x]
        assert x not in visited
        visited.add(x)
    assert visited == alive


def run(perm, labels, mode, audit=True):
    rows, f, obs = oc.init(perm, labels, mode)
    lab, d = oc.bands(rows, f, obs)
    records = [dict(id=i, birth=0, death=None, origin="initial") for i in range(d)]
    live = {i: i for i in range(d)}
    steps, edges, D = [], [], []
    prods = fallback = p_split = p_net = 0
    t = 0
    while len(rows) > 1:
        if audit:
            verify_original(rows, f, obs, perm, labels, mode)
        lab, d = oc.bands(rows, f, obs)
        D.append(d)
        inverse = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[inverse[y]] == lab[y]}
        if block:
            kind = "block"
            removed = block
            next_rows, next_f, next_obs = oc.induce(rows, f, obs, removed)
            prods += len({(lab[x], len(next_obs[x]) if mode == "itin" else next_obs[x])
                          for x in next_rows if f[x] in removed})
        else:
            kind = "phase"
            atoms, corner, _, _ = oc.structure(rows, f, lab)
            selected = ph.phases(rows, f, lab, atoms, corner)
            if not selected:
                fallback += 1
                selected = [key for key in atoms if key[0] != key[1]][:1]
            removed = {rows[i] for key in selected
                       for i in range(atoms[key][0], atoms[key][1])}
            next_rows, next_f, next_obs = oc.induce(rows, f, obs, removed)
            prods += len(selected)
        assert 0 < len(next_rows) < len(rows)
        next_lab, next_d = oc.bands(next_rows, next_f, next_obs)
        parents = collections.defaultdict(set)
        children = collections.defaultdict(set)
        domains = collections.defaultdict(list)
        for x in next_rows:
            a, b = lab[x], next_lab[x]
            parents[b].add(a)
            children[a].add(b)
            domains[b].append(x)
        split = sum(max(0, len(v) - 1) for v in children.values())
        if kind == "block":
            p_split += split
            p_net += max(0, next_d - d)
            assert max(0, next_d - d) <= split
        else:
            assert next_d <= d, (t, d, next_d)
        next_live = {}
        for b in range(next_d):
            old = parents[b]
            inherited = False
            if len(old) == 1:
                a = next(iter(old))
                inherited = len(children[a]) == 1 and all(
                    f[x] == next_f[x] and obs[x] == next_obs[x] for x in domains[b])
            if inherited:
                next_live[b] = live[a]
            else:
                origin = ("block_split" if any(len(children[a]) > 1 for a in old)
                          else "block_composite") if kind == "block" else "pair_composite"
                identity = len(records)
                records.append(dict(id=identity, birth=t + 1, death=None, origin=origin))
                next_live[b] = identity
            for a in sorted(old):
                edges.append([t, live[a], next_live[b]])
        preserved = set(next_live.values())
        for identity in live.values():
            if identity not in preserved:
                records[identity]["death"] = t + 1
        steps.append(dict(round=t, kind=kind, rows=len(rows), bands=d,
                          next_rows=len(next_rows), next_bands=next_d,
                          gross_splits=split, net_change=next_d - d))
        rows, f, obs, live = next_rows, next_f, next_obs, next_live
        t += 1
    if audit:
        verify_original(rows, f, obs, perm, labels, mode)
    for identity in live.values():
        records[identity]["death"] = t
    for record in records:
        record["lifetime"] = record["death"] - record["birth"]
    assert sum(r["lifetime"] for r in records) == sum(D)
    assert sum(D) == t * D[0] + sum((t - 1 - j) * (D[j + 1] - D[j])
                                   for j in range(t - 1))
    reference = ph.run(perm, labels, mode)
    assert reference == dict(R=t, D=D, prods=prods, fb=fallback)
    hist = {}
    for origin in ("initial", "block_split", "block_composite", "pair_composite"):
        hist[origin] = dict(sorted(collections.Counter(
            r["lifetime"] for r in records if r["origin"] == origin).items()))
    split_records = [r for r in records if r["origin"] == "block_split"]
    summary = dict(n=len(perm), d0=D[0], rounds=t, band_work=sum(D), max_d=max(D),
                   p_split=p_split, p_net=p_net, productions=prods, fallbacks=fallback,
                   max_split_lifetime=max((r["lifetime"] for r in split_records), default=0),
                   split_births=len(split_records), histograms=hist)
    return dict(summary=summary, steps=steps, records=records, parent_edges=edges)


def cases():
    for m in (2, 5, 12, 20, 40):
        k, b = family(m)
        p = perm_of(b)
        labels = [None] * len(p)
        order = {i: r for r, i in enumerate(sorted(b, key=lambda i: b[i].top))}
        for i, band in b.items():
            for j in range(band.width):
                labels[band.top + j] = order[i]
        yield f"minimal_k{k}", p, labels
    for size in (16, 64, 256):
        yield f"two_storey_{size}", *oc.perm_input(oc.two_storey(size))
    for k in (4, 8, 16, 32, 48, 64):
        yield f"tiers_k{k}", *oc.tier_double(k)
    yield "binary_L25", *oc.bwt_input(Lk(25))
    for k in (21, 81):
        yield f"rotation_k{k}", *oc.bwt_input(oc.rotation(k))
    corpus = rc.corpus()
    for name in ("random binary 800", "Fibonacci 610", "Thue-Morse 1024",
                 "journal text 2500", "periodic+noise 1500"):
        yield name, *oc.bwt_input(corpus[name])


def random_cycle(n, rng):
    orbit = list(range(n))
    rng.shuffle(orbit)
    p = [None] * n
    for x, y in zip(orbit, orbit[1:] + orbit[:1]):
        p[x] = y
    return oc.perm_input(p)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, default=Path(__file__).parent / "results.json")
    parser.add_argument("--search", type=int, default=300)
    args = parser.parse_args()
    result = dict(source_pin="c3f6f0b5fb08df07b56e0ce61980139085f91b16", cases={}, search={})
    for name, p, labels in cases():
        for mode in ("itin", "height"):
            key = f"{name}/{mode}"
            out = run(p, labels, mode)
            result["cases"][key] = out
            print(key, json.dumps(out["summary"], sort_keys=True), flush=True)
    rng = random.Random(20261208)
    best = None
    hist = collections.Counter()
    for trial in range(args.search):
        n = rng.randrange(8, 129)
        p, labels = random_cycle(n, rng)
        out = run(p, labels, "itin")
        s = out["summary"]
        hist[s["max_split_lifetime"]] += 1
        if best is None or s["max_split_lifetime"] > best["summary"]["max_split_lifetime"]:
            best = dict(trial=trial, perm=p, labels=labels, **out)
    result["search"] = dict(seed=20261208, trials=args.search,
                            max_lifetime_histogram=dict(sorted(hist.items())), witness=best)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    print("search", json.dumps({k: v for k, v in result["search"].items() if k != "witness"}))
    if best:
        print("best", json.dumps(best["summary"], sort_keys=True))


if __name__ == "__main__":
    main()
