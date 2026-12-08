"""Finite, exact tier-family comparison; see the frozen PROTOCOL.md."""

import contextlib
import csv
import hashlib
import io
import itertools
import json
import math
from pathlib import Path
import random
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import phase_rounds as ph

OUT = Path(__file__).resolve().parent
SEEDS = (9, 19, 29)
TIERS = (4, 8, 12, 16, 24, 32, 48, 64)


def single_cycle(perm):
    seen = set()
    x = 0
    while x not in seen:
        seen.add(x)
        x = perm[x]
    return x == 0 and len(seen) == len(perm)


def check_state(perm, original_labels, rows, successors, observables):
    """Independent first-return oracle from original arrows, not prior state."""
    assert rows == sorted(set(rows)) and rows
    kept = set(rows)
    assert set(successors) == set(successors.values()) == kept
    for row in rows:
        word = [original_labels[row]]
        target = perm[row]
        while target not in kept:
            word.append(original_labels[target])
            target = perm[target]
            assert len(word) <= len(perm)
        assert successors[row] == target
        assert observables[row] == tuple(word)
    assert sum(len(observables[row]) for row in rows) == len(perm)


def end_stretches(atoms, corners, sources):
    candidates = sorted(
        (lo, hi, key)
        for key, (lo, hi, _) in atoms.items()
        if key[0] in sources and key[1] not in sources
    )
    runs = []
    for lo, hi, key in candidates:
        if runs and runs[-1][1] == lo and lo not in corners:
            runs[-1][1] = hi
            runs[-1][2].append(key)
        else:
            runs.append([lo, hi, [key]])
    return [
        key
        for lo, hi, keys in runs
        if lo in corners or hi in corners
        for key in keys
    ]


def hybrid(rows, successors, labels, d, atoms, corners, rng):
    fixed = ph.phases(rows, successors, labels, atoms, corners)
    fixed_p = {a for a, _ in fixed}
    fixed_q = {b for _, b in fixed}
    assert not fixed_p & fixed_q
    free = sorted(set(range(d)) - fixed_p - fixed_q)
    best = None
    for _ in range(16):
        sources = fixed_p | {a for a in free if rng.random() < 0.5}
        selected = end_stretches(atoms, corners, sources)
        assert set(fixed) <= set(selected)
        mass = sum(atoms[key][1] - atoms[key][0] for key in selected)
        if best is None or mass > best[0]:
            best = (mass, selected)
    return best[1], fixed


def stretch(rows, successors, labels, d, atoms, corners, rng):
    best = None
    for _ in range(16):
        sources = {a for a in range(d) if rng.random() < 0.5}
        selected = oc.choose(rows, successors, labels, d, atoms, corners, sources, "stretch")
        mass = sum(atoms[key][1] - atoms[key][0] for key in selected)
        if best is None or mass > best[0]:
            best = (mass, selected)
    fallback = best[0] == 0
    if fallback:
        for _ in range(16):
            sources = {a for a in range(d) if rng.random() < 0.5}
            selected = oc.choose(rows, successors, labels, d, atoms, corners, sources, "full")
            mass = sum(atoms[key][1] - atoms[key][0] for key in selected)
            if mass > best[0]:
                best = (mass, selected)
    return best[1], fallback


def run(perm, original_labels, policy, seed):
    assert single_cycle(perm)
    rows, successors, obs = oc.init(perm, original_labels, "itin")
    rng = random.Random(seed)
    trace = []
    prods = fallbacks = 0
    check_state(perm, original_labels, rows, successors, obs)
    while len(rows) > 1:
        labels, d = oc.bands(rows, successors, obs)
        inverse = {y: x for x, y in successors.items()}
        block = {y for y in rows if labels[inverse[y]] == labels[y]}
        added = 0
        if block:
            removed = block
            operation = "block"
        else:
            atoms, corners, _, _ = oc.structure(rows, successors, labels)
            operation = "pair"
            fallback = False
            if policy == "phase":
                selected = ph.phases(rows, successors, labels, atoms, corners)
                if not selected:
                    fallback = True
                    selected = [key for key in atoms if key[0] != key[1]][:1]
            elif policy == "hybrid":
                selected, fixed = hybrid(rows, successors, labels, d, atoms, corners, rng)
                added = sum(atoms[key][1] - atoms[key][0] for key in set(selected) - set(fixed))
            else:
                selected, fallback = stretch(rows, successors, labels, d, atoms, corners, rng)
            fallbacks += fallback
            assert not {a for a, _ in selected} & {b for _, b in selected}
            removed = {rows[i] for key in selected for i in range(atoms[key][0], atoms[key][1])}
        assert 0 < len(removed) < len(rows)
        rows2, successors2, obs2 = oc.induce(rows, successors, obs, removed)
        d2 = oc.bands(rows2, successors2, obs2)[1]
        if operation == "block":
            productions = len({(labels[x], len(obs2[x])) for x in rows2 if successors[x] in removed})
        else:
            productions = len(selected)
            if not fallback:
                assert d2 <= d, (policy, seed, len(rows), d, d2)
            atom_of = {rows[i]: key for key in selected for i in range(atoms[key][0], atoms[key][1])}
            predicted = d + sum(1 - atoms[key][2] for key in selected) - oc.price_T(rows, successors, labels, removed, atom_of)
            assert d2 <= predicted
        prods += productions
        trace.append(dict(round=len(trace), operation=operation, rows=len(rows), bands=d,
                          removed=len(removed), after_bands=d2, productions=productions,
                          added_hybrid_mass=added))
        check_state(perm, original_labels, rows2, successors2, obs2)
        rows, successors, obs = rows2, successors2, obs2
    assert len(obs[rows[0]]) == len(perm)
    assert prods >= oc.floor_r2(perm, original_labels)
    result = dict(R=len(trace), D=[row["bands"] for row in trace], prods=prods, fb=fallbacks)
    if policy == "phase":
        reference = ph.run(perm, original_labels, "itin")
    elif policy == "stretch":
        reference = oc.run(perm, original_labels, "itin", "stretch", random.Random(seed))
    else:
        reference = None
    if reference is not None:
        assert all(result[key] == reference[key] for key in result)
    return result, trace


def exhaustive():
    count = executions = rounds = 0
    for alphabet, maximum in ((2, 7), (3, 5)):
        for n in range(2, maximum + 1):
            for column in itertools.product(range(alphabet), repeat=n):
                perm, labels = oc.bwt_input(column)
                if not single_cycle(perm):
                    continue
                count += 1
                for policy in ("phase", "stretch", "hybrid"):
                    result, _ = run(perm, labels, policy, 9)
                    executions += 1
                    rounds += result["R"]
    return dict(single_cycle_columns=count, policy_executions=executions, checked_rounds=rounds)


def main():
    checks = exhaustive()
    summaries, traces = [], []
    for k in TIERS:
        perm, labels = oc.tier_double(k)
        initial_d = max(labels) + 1
        for policy in ("phase", "stretch", "hybrid"):
            for seed in ((9,) if policy == "phase" else SEEDS):
                result, trace = run(perm, labels, policy, seed)
                row = dict(k=k, n=len(perm), initial_bands=initial_d, floor=oc.floor_r2(perm, labels),
                           policy=policy, seed=seed, rounds=result["R"],
                           rounds_over_log2_n=result["R"] / math.log2(len(perm)),
                           sum_bands_over_initial=sum(result["D"]) / initial_d,
                           max_bands_over_initial=max(result["D"]) / initial_d,
                           productions=result["prods"], fallbacks=result["fb"],
                           added_hybrid_mass=sum(t["added_hybrid_mass"] for t in trace))
                summaries.append(row)
                traces.extend(dict(k=k, policy=policy, seed=seed, **entry) for entry in trace)
                print(json.dumps(row), flush=True)
    for name, rows in (("summary.csv", summaries), ("rounds.csv", traces)):
        with (OUT / name).open("w", newline="") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(rows[0]))
            writer.writeheader()
            writer.writerows(rows)
    manifest = dict(source_commit="c3f6f0b5fb08df07b56e0ce61980139085f91b16",
                    protocol_commit="96e11e9bf", python=sys.version, seeds=SEEDS,
                    tiers=TIERS, exhaustive=checks, measured_executions=len(summaries),
                    measured_rounds=len(traces), mismatches=0,
                    source_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest()
                                   for p in (JOURNAL / "phase_rounds.py", JOURNAL / "observable_recompression_check.py")})
    (OUT / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest), flush=True)


if __name__ == "__main__":
    main()
