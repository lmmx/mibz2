"""Exact original-row witnesses for block compounding (journal T24)."""

import argparse
import bisect
import collections
import contextlib
import hashlib
import io
import itertools
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
sys.path.insert(0, str(JOURNAL))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as reference


def single_cycle(perm):
    """Return True iff `perm` is a single cycle on `0..len(perm)-1`."""
    seen = set()
    row = 0
    while row not in seen:
        seen.add(row)
        row = perm[row]
    return row == 0 and len(seen) == len(perm)


def validate(state, perm, labels):
    """Reconstruct each return directly from the ORIGINAL arrows and labels."""
    rows, arrows, words = state
    assert rows
    kept = set(rows)
    assert set(arrows.values()) == kept
    assert sum(map(len, words.values())) == len(perm)
    for row in rows:
        word = [labels[row]]
        target = perm[row]
        while target not in kept:
            word.append(labels[target])
            target = perm[target]
            assert len(word) <= len(perm)
        assert target == arrows[row]
        assert tuple(word) == words[row]


def geometry(state):
    """Return geometric translation bands for `state`."""
    rows, arrows, _ = state
    return reference.rc.bands_of(rows, arrows)


def metadata(state):
    """Return itinerary band labels, count, atoms, corners, and block rows."""
    rows, arrows, words = state
    lab, count = reference.bands(rows, arrows, words)
    atoms, corners, inverse, _ = reference.structure(rows, arrows, lab)
    block = {row for row in rows if lab[inverse[row]] == lab[row]}
    return lab, count, atoms, corners, block


def select(state, partition, policy="stretch"):
    """Return the original rows removed by `policy` for `partition`."""
    rows, arrows, _ = state
    lab, count, atoms, corners, _ = metadata(state)
    chosen = reference.choose(rows, arrows, lab, count, atoms, corners, partition, policy)
    removed = {rows[i] for atom in chosen for i in range(atoms[atom][0], atoms[atom][1])}
    return removed


def _has_interior_cutoff_tie(atoms, corners, partition):
    """Return True iff `choose(..., 'stretch')` faces an interior-run mass tie at the cutoff."""
    cand = sorted(
        (lo, hi, key)
        for key, (lo, hi, _) in atoms.items()
        if key[0] in partition and key[1] not in partition
    )
    cs = sorted(corners)
    runs = []
    for lo, hi, key in cand:
        if runs and runs[-1][1] == lo and lo not in corners:
            runs[-1][1] = hi
            runs[-1][2].append(key)
        else:
            runs.append([lo, hi, [key]])
    whole, interior = [], []
    for lo, hi, ks in runs:
        idx = bisect.bisect_right(cs, lo) - 1
        segl, segr = cs[idx], cs[idx + 1]
        if lo == segl and hi == segr:
            whole.append(ks)
        elif lo != segl and hi != segr:
            interior.append(ks)
    if whole and len(interior) > len(whole):
        masses = sorted(
            (sum(atoms[key][1] - atoms[key][0] for key in ks) for ks in interior),
            reverse=True,
        )
        return masses[len(whole) - 1] == masses[len(whole)]
    return False


def maximum_choices(state):
    """Return all distinct globally maximum-mass stretch moves (exponential oracle)."""
    _, count, _, _, _ = metadata(state)
    best = 0
    choices = {}
    for mask in range(1, (1 << count) - 1):
        partition = {a for a in range(count) if mask >> a & 1}
        removed = select(state, partition)
        if len(removed) > best:
            best = len(removed)
            choices.clear()
        if len(removed) == best and removed:
            choices.setdefault(tuple(sorted(removed)), (mask, partition))
    return best, choices


def row(state, op=None, removed=None, partition=None):
    """Format a compact trace entry for `state`."""
    return {
        "op": op,
        "n": len(state[0]),
        "d": reference.bands(*state)[1],
        "geometric_d": geometry(state)[1],
        "removed": sorted(removed or []),
        "partition": sorted(partition or []),
    }


def replay():
    """Replay the c^9 b^36 a^35 witness under lifted, c1, and stretch modes."""
    column = [2] * 9 + [1] * 36 + [0] * 35
    perm, labels = reference.bwt_input(column)
    assert single_cycle(perm)
    operations = ["B", 1, 2, "B", 1, 1, "B", 54, 29, 62, "B"]
    results = {}
    for mode in ("lifted-certificate", "itinerary-numeric-c1", "itinerary-numeric-stretch"):
        state = reference.init(perm, labels, "itin")
        trace = [row(state)]
        for op in operations:
            rows, arrows, _ = state
            lab, count, atoms, corners, block = metadata(state)
            geometric, _ = geometry(state)
            assert lab == geometric
            maximum_mass = None if op == "B" else maximum_choices(state)[0]
            price_t = None
            pred_d = None
            if mode == "lifted-certificate":
                inverse = {target: source for source, target in arrows.items()}
                if op == "B":
                    removed = {r for r in rows if geometric[inverse[r]] == geometric[r]}
                    partition = set()
                    legal = removed == block
                else:
                    old_partition = {geometric[r] for r in rows if op >> geometric[r] & 1}
                    partition = {lab[r] for r in rows if geometric[r] in old_partition}
                    rc_atoms = reference.rc.atoms(rows, arrows, geometric)
                    removed = set().union(*[
                        value[0] for (a, b), value in rc_atoms.items()
                        if a in old_partition and b not in old_partition and value[1] <= 0
                    ])
                    legal = removed == select(state, partition, "stretch")
            elif op == "B":
                removed, partition, legal = block, set(), True
            else:
                partition = {a for a in set(lab.values()) if op >> a & 1}
                policy = "c1" if mode.endswith("c1") else "stretch"
                removed = select(state, partition, policy)
                legal = removed == select(state, partition, "stretch")
            assert removed and removed != set(rows)
            if op != "B":
                assert not block
                assert not (removed & {arrows[u] for u in removed})
                chosen = reference.choose(
                    rows, arrows, lab, count, atoms, corners, partition, "stretch"
                )
                atom_of = {
                    rows[i]: atom for atom in chosen for i in range(atoms[atom][0], atoms[atom][1])
                }
                assert set(atom_of) == removed
                price_t = reference.price_T(rows, arrows, lab, removed, atom_of)
                pred_d = count + sum(1 - atoms[atom][2] for atom in chosen) - price_t
            state = reference.induce(*state, removed)
            validate(state, perm, labels)
            entry = row(state, op, removed, partition)
            if pred_d is not None:
                assert entry["d"] == pred_d
                assert entry["d"] <= count
                entry["price_T"] = price_t
                entry["exact_price_matches"] = True
            entry["exact_archived_stretch_selection"] = legal
            entry["maximum_pair_mass"] = maximum_mass
            entry["block_priority_obeyed"] = op == "B" or not block
            trace.append(entry)
        results[mode] = trace
    assert [(item["n"], item["geometric_d"]) for item in results["lifted-certificate"]] == [
        (80, 3), (70, 4), (61, 4), (51, 4), (48, 5), (39, 5),
        (30, 5), (28, 6), (26, 6), (18, 6), (15, 6), (14, 7),
    ]
    return {"column": column, "traces": results}


def maximum_certificate_search():
    """Explore all max-mass tie branches on the published 80-row input."""
    column = [2] * 9 + [1] * 36 + [0] * 35
    perm, labels = reference.bwt_input(column)
    initial = reference.init(perm, labels, "itin")
    todo = [(initial, [row(initial)])]
    seen = set()
    best = {"d": 3, "trace": [row(initial)]}
    terminal = 0
    interior_ties = 0
    while todo:
        state, trace = todo.pop()
        key = tuple(state[0])
        if key in seen:
            continue
        seen.add(key)
        assert len(seen) <= 10000
        validate(state, perm, labels)
        _, count, atoms, corners, block = metadata(state)
        if count > best["d"]:
            best = {"d": count, "trace": trace}
        if len(state[0]) == 1:
            terminal += 1
            continue
        if block:
            choices = {tuple(sorted(block)): ("B", set())}
        else:
            for mask in range(1, (1 << count) - 1):
                partition = {a for a in range(count) if mask >> a & 1}
                if _has_interior_cutoff_tie(atoms, corners, partition):
                    interior_ties += 1
            _, choices = maximum_choices(state)
            assert choices
        for removed, (op, partition) in choices.items():
            child = reference.induce(*state, set(removed))
            if op != "B":
                assert reference.bands(*child)[1] <= count
            todo.append((child, trace + [row(child, op, removed, partition)]))
    return {
        "states": len(seen),
        "terminal_states": terminal,
        "dead_ends": 0,
        "interior_cutoff_ties": interior_ties,
        "max_bands": best,
    }


def shrink_certificate():
    """Run greedy integer-width reduction retaining the frozen numeric-mask schedule."""
    operations = ["B", 1, 2, "B", 1, 1, "B", 54, 29, 62, "B"]
    attempts = []

    def attempt(widths):
        column = [2] * widths[0] + [1] * widths[1] + [0] * widths[2]
        perm, labels = reference.bwt_input(column)
        if not single_cycle(perm):
            return None
        state = reference.init(perm, labels, "itin")
        trace = [row(state)]
        for op in operations:
            lab, _, _, _, block = metadata(state)
            if op == "B":
                removed, partition = block, set()
            elif block:
                return None
            else:
                partition = {a for a in set(lab.values()) if op >> a & 1}
                removed = select(state, partition)
            if not removed or len(removed) == len(state[0]):
                return None
            state = reference.induce(*state, removed)
            validate(state, perm, labels)
            trace.append(row(state, op, removed, partition))
        return trace if max(entry["d"] for entry in trace) > 6 else None

    widths = [9, 36, 35]
    best = attempt(widths)
    assert best is not None
    changed = True
    while changed:
        changed = False
        for coordinate in range(3):
            # Search every smaller value: one-step reductions can change cycle parity.
            for value in range(1, widths[coordinate]):
                candidate = widths.copy()
                candidate[coordinate] = value
                trace = attempt(candidate)
                attempts.append({"widths": candidate, "witness": trace is not None})
                if trace is not None:
                    widths, best, changed = candidate, trace, True
                    break
    return {"attempts": attempts, "widths": widths, "trace": best}


def search_small():
    """Enumerate every distinct stretch successor across exact binary and ternary columns."""
    tested = collections.Counter()
    best = None
    binary_instances = set()
    for alphabet, max_length in ((2, 9), (3, 7)):
        prefix = "binary" if alphabet == 2 else "ternary"
        for length in range(2, max_length + 1):
            for column in itertools.product(range(alphabet), repeat=length):
                perm, labels = reference.bwt_input(column)
                if not single_cycle(perm):
                    continue
                if len(set(column)) < alphabet:
                    # Every 2-symbol word over {0,1,2} of length <= 7 is order-isomorphic to a
                    # {0,1} column already covered by the (2, 9) pass.
                    assert (tuple(perm), tuple(labels)) in binary_instances
                    tested["skipped_relabelled_binary"] += 1
                    continue
                if alphabet == 2:
                    binary_instances.add((tuple(perm), tuple(labels)))
                tested["columns"] += 1
                tested[f"{prefix}_columns"] += 1
                initial = reference.init(perm, labels, "itin")
                d0 = reference.bands(*initial)[1]
                todo = [(initial, [row(initial)])]
                seen = set()
                while todo:
                    state, trace = todo.pop()
                    key = tuple(state[0])
                    if key in seen:
                        continue
                    seen.add(key)
                    tested["states"] += 1
                    tested[f"{prefix}_states"] += 1
                    if tested["states"] > 100000:
                        return {"counts": dict(tested), "stop": "100000-state budget", "best": best}
                    validate(state, perm, labels)
                    _, d, _, _, block = metadata(state)
                    if best is None or d / d0 > best["ratio"]:
                        best = {"ratio": d / d0, "column": list(column), "d0": d0, "trace": trace}
                    if d > 2 * d0:
                        return {"counts": dict(tested), "stop": "counterexample", "best": best}
                    if len(state[0]) == 1:
                        continue
                    choices = {tuple(sorted(block)): ("B", set())} if block else {}
                    if not block:
                        for mask in range(1, (1 << d) - 1):
                            partition = {a for a in range(d) if mask >> a & 1}
                            removed = select(state, partition)
                            if removed:
                                choices.setdefault(tuple(sorted(removed)), (mask, partition))
                        assert choices
                    for removed, (op, partition) in choices.items():
                        child = reference.induce(*state, set(removed))
                        if op != "B":
                            assert reference.bands(*child)[1] <= d
                        todo.append((child, trace + [row(child, op, removed, partition)]))
    tested["dead_ends"] = 0
    return {"counts": dict(tested), "stop": "complete", "best": best}


def main():
    """Run replay, max-mass search, width shrink, and optional small-column search."""
    parser = argparse.ArgumentParser()
    parser.add_argument("--small", action="store_true")
    args = parser.parse_args()
    result = {"replay": replay()}
    result["maximum_certificate"] = maximum_certificate_search()
    result["shrink_certificate"] = shrink_certificate()
    if args.small:
        result["small_search"] = search_small()
    result["sources"] = {
        name: hashlib.sha256((JOURNAL / name).read_bytes()).hexdigest()
        for name in ("observable_recompression_check.py", "recompression_check.py", "rauzy_pieces.py")
    }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
