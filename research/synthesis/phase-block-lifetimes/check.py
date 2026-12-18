"""Exact record-lifetime census for the journal's itinerary phase policy."""
from __future__ import annotations

import argparse
import collections
import contextlib
import csv
import io
import itertools
import json
from pathlib import Path
import random
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import phase_rounds as phase
    import recompression_check as rc
    from minimal_stratum_chain_check import family, perm_of


def cycle(p):
    seen = set()
    x = 0
    while x not in seen:
        seen.add(x)
        x = p[x]
    return x == 0 and len(seen) == len(p)


def direct_check(p, labels, rows, f, obs):
    keep = set(rows)
    for x in rows:
        word = [labels[x]]
        y = p[x]
        while y not in keep:
            word.append(labels[y])
            y = p[y]
        assert f[x] == y and obs[x] == tuple(word)


def groups(rows, lab):
    result = collections.defaultdict(list)
    for x in rows:
        result[lab[x]].append(x)
    return list(result.values())


def trace(p, labels, validate=True):
    assert cycle(p), "requires one cycle"
    rows, f, obs = oc.init(p, labels, "itin")
    records = []

    def born(t, kind, support, growth=False):
        rid = len(records)
        records.append(dict(id=rid, birth=t, death=None, kind=kind,
                            initial_rows=support, growth_block=growth,
                            rounds=0, phases=0))
        return rid

    lab, d = oc.bands(rows, f, obs)
    active = {lab[g[0]]: born(0, "initial", g) for g in groups(rows, lab)}
    D, rounds, block_growth, productions, fallback = [], [], 0, 0, 0
    t = 0
    while len(rows) > 1:
        if validate:
            direct_check(p, labels, rows, f, obs)
        lab, d = oc.bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        U = {y for y in rows if lab[finv[y]] == lab[y]}
        kind = "block" if U else "pair"
        for rid in active.values():
            records[rid]["rounds"] += 1
            records[rid]["phases"] += kind == "pair"
        if U:
            nr, nf, no = oc.induce(rows, f, obs, U)
            productions += len({(lab[x], len(no[x])) for x in nr if f[x] in U})
        else:
            atoms, corners, _, _ = oc.structure(rows, f, lab)
            selected = phase.phases(rows, f, lab, atoms, corners)
            if not selected:
                fallback += 1
                selected = [k for k in atoms if k[0] != k[1]][:1]
            U = {rows[i] for k in selected for i in range(atoms[k][0], atoms[k][1])}
            assert U and len(U) < len(rows)
            nr, nf, no = oc.induce(rows, f, obs, U)
            productions += len(selected)
        nl, nd = oc.bands(nr, nf, no)
        growth = max(nd - d, 0) if kind == "block" else 0
        block_growth += growth
        if kind == "pair":
            assert nd <= d, (d, nd)
        new_active, candidates = {}, collections.defaultdict(list)
        new_groups = groups(nr, nl)
        for g in new_groups:
            old = {lab[x] for x in g}
            unchanged = len(old) == 1 and all(nf[x] == f[x] and no[x] == obs[x] for x in g)
            if unchanged:
                candidates[next(iter(old))].append(g)
            else:
                new_active[nl[g[0]]] = born(t + 1, kind + "-composite", g, bool(growth))
        for old, gs in candidates.items():
            gs.sort(key=lambda g: (-len(g), g[0]))
            new_active[nl[gs[0][0]]] = active[old]
            for g in gs[1:]:
                new_active[nl[g[0]]] = born(t + 1, kind + "-split", g, bool(growth))
        retired = set(active.values()) - set(new_active.values())
        for rid in retired:
            records[rid]["death"] = t + 1
        rounds.append(dict(t=t, kind=kind, n=len(rows), d=d, n_after=len(nr),
                           d_after=nd, positive_growth=growth,
                           births=sum(records[r]["birth"] == t + 1 for r in new_active.values())))
        rows, f, obs, active = nr, nf, no, new_active
        t += 1
    for rid in active.values():
        records[rid]["death"] = t
    assert sum(r["rounds"] for r in records) == sum(D)
    assert all(r["rounds"] == r["death"] - r["birth"] for r in records)
    if validate:
        direct_check(p, labels, rows, f, obs)
        ref = phase.run(p, labels, "itin")
        assert (D, t, productions, fallback) == (ref["D"], ref["R"], ref["prods"], ref["fb"])
    block_records = [r for r in records if r["kind"].startswith("block-")]
    growth_records = [r for r in block_records if r["growth_block"]]
    hist = collections.Counter(r["phases"] for r in block_records)
    summary = dict(n=len(p), d0=D[0] if D else d, R=t, sum_d=sum(D), max_d=max(D, default=d),
                   P_split=block_growth, block_births=len(block_records),
                   max_block_lifetime=max((r["rounds"] for r in block_records), default=0),
                   max_block_phases=max((r["phases"] for r in block_records), default=0),
                   max_growth_block_phases=max((r["phases"] for r in growth_records), default=0),
                   block_phase_hist=dict(sorted(hist.items())), productions=productions, fallback=fallback)
    return summary, records, rounds



def verify_fibonacci_geometry(p, labels, q):
    """Check the proof's band charts and both phase tie outcomes on this input."""
    rows, f, obs = oc.init(p, labels, "itin")
    for _ in range(q):
        lab, d = oc.bands(rows, f, obs)
        gs = groups(rows, lab)
        assert d == 2
        a, b = map(len, gs)
        U, V = obs[gs[0][0]], obs[gs[1][0]]
        c = a - b
        pos = {x: i for i, x in enumerate(rows)}
        assert 0 < c < b
        assert all(pos[f[x]] == (i + b) % (a + b) for i, x in enumerate(rows))
        finv = {y: x for x, y in f.items()}
        deleted = {y for y in rows if lab[finv[y]] == lab[y]}
        assert deleted == set(rows[b:a])
        rows, f, obs = oc.induce(rows, f, obs, deleted)
        lab, d = oc.bands(rows, f, obs)
        gs = groups(rows, lab)
        assert d == 3 and list(map(len, gs)) == [c, b - c, b]
        assert [obs[g[0]] for g in gs] == [U + U, U, V]
        # Both equally maximal phases produce the same two-band geometry.
        outcomes = []
        for deleted in (set(rows[:b]), set(rows[b:])):
            nr, nf, no = oc.induce(rows, f, obs, deleted)
            nl, nd = oc.bands(nr, nf, no)
            ng = groups(nr, nl)
            assert nd == 2 and list(map(len, ng)) == [c, b - c]
            npos = {x: i for i, x in enumerate(nr)}
            assert all(npos[nf[x]] == (i + b - c) % b for i, x in enumerate(nr))
            words = [no[g[0]] for g in ng]
            assert words in ([V + U + U, V + U], [U + U + V, U + V])
            outcomes.append((nr, nf, no))
        atoms, corners, _, _ = oc.structure(rows, f, lab)
        selected = phase.phases(rows, f, lab, atoms, corners)
        deleted = {rows[i] for k in selected for i in range(atoms[k][0], atoms[k][1])}
        assert deleted in (set(rows[:b]), set(rows[b:]))
        rows, f, obs = oc.induce(rows, f, obs, deleted)
        assert (rows, f, obs) in outcomes
    assert len(rows) == 2


def cases():
    for k in (4, 8, 16, 32, 48, 64):
        yield f"tiers-{k}", oc.tier_double(k)
    for m in (2, 5, 12, 20, 40, 80):
        k, b = family(m)
        p = perm_of(b)
        labels = [None] * len(p)
        for i, item in b.items():
            for j in range(item.width):
                labels[item.top + j] = i
        yield f"minimal-stratum-{k}", (p, labels)
    for m in (16, 32, 64, 128, 256, 512):
        yield f"two-storey-{m}", oc.perm_input(oc.two_storey(m))
    yield "compounding-80", oc.bwt_input(tuple([2] * 9 + [1] * 36 + [0] * 35))
    for name, col in rc.corpus().items():
        p, labels = oc.bwt_input(col)
        if cycle(p):
            yield name, (p, labels)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    result = []
    best = None
    for name, (p, labels) in cases():
        if not cycle(p):
            continue
        summary, records, rounds = trace(p, labels)
        result.append(dict(case=name, **summary))
        (args.out / (name.replace(" ", "-").replace("/", "-") + ".json")).write_text(
            json.dumps(dict(case=name, permutation=p, labels=labels, summary=summary,
                            records=records, rounds=rounds), separators=(",", ":")) + "\n")
        print(name, json.dumps(summary), flush=True)
        if best is None or summary["max_growth_block_phases"] > best[0]:
            best = (summary["max_growth_block_phases"], name)
    totals = collections.Counter()
    histogram = collections.Counter()
    for sigma, max_n in ((2, 10), (3, 7)):
        for n in range(2, max_n + 1):
            for col in itertools.product(range(sigma), repeat=n):
                p, labels = oc.bwt_input(col)
                if not cycle(p):
                    continue
                summary, _, _ = trace(p, labels)
                totals["exhaustive_cases"] += 1
                totals["exhaustive_rounds"] += summary["R"]
                totals["max_block_phases"] = max(totals["max_block_phases"], summary["max_block_phases"])
                totals["max_P_split"] = max(totals["max_P_split"], summary["P_split"])
                histogram.update(summary["block_phase_hist"])
    # Adaptive arm prospectively recorded in LOG.md: two-run Fibonacci family.
    fib = [0, 1]
    while len(fib) <= 23:
        fib.append(fib[-1] + fib[-2])
    fibonacci = []
    for q in range(1, 11):
        a, b = fib[2 * q + 2], fib[2 * q + 1]
        p, labels = oc.bwt_input(tuple([1] * a + [0] * b))
        summary, records, rounds = trace(p, labels)
        verify_fibonacci_geometry(p, labels, q)
        expected_D = [2, 3] * q + [2]
        assert [r["d"] for r in rounds] == expected_D
        assert summary["R"] == 2 * q + 1
        assert summary["P_split"] == q
        assert summary["sum_d"] == 5 * q + 2
        assert summary["max_block_phases"] == 1
        assert summary["block_births"] == q
        assert summary["productions"] == 3 * q + 1
        assert all(r["phases"] == 1 for r in records if r["kind"].startswith("block-"))
        fibonacci.append(dict(q=q, a=a, b=b, **summary, rounds=rounds))
    (args.out / "fibonacci.json").write_text(json.dumps(fibonacci, indent=2) + "\n")
    print("fibonacci recurrence: q=1..10, n=5..28657, all exact", flush=True)
    rng = random.Random(291208)
    for n in (16, 32, 64, 128):
        for _ in range(32):
            order = list(range(n))
            rng.shuffle(order)
            p = [0] * n
            for i, x in enumerate(order):
                p[x] = order[(i + 1) % n]
            p, labels = oc.perm_input(p)
            summary, _, _ = trace(p, labels)
            totals["random_cases"] += 1
            totals["random_rounds"] += summary["R"]
            histogram.update(summary["block_phase_hist"])
    (args.out / "summary.json").write_text(json.dumps(dict(cases=result, validation=totals,
        validation_block_phase_hist=dict(sorted(histogram.items())), largest_growth_lifetime=best), indent=2) + "\n")
    print("validation", json.dumps(totals), "largest growth lifetime", best, flush=True)
    keys = list(result[0])
    with (args.out / "summary.csv").open("w", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=keys)
        writer.writeheader()
        writer.writerows(result)


if __name__ == "__main__":
    main()
