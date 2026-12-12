"""Observed windows for one worker to touch an upcoming piece. See windows.md."""

from collections import defaultdict
import gzip
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tour-release"))
from timeline import N, SCAN, WORKERS, describe, require  # noqa: E402

QUANTA = (2, 8, 32, 64, 128, 256)
PREVIOUS = {"LC": [63.68, 63.69, 73.41, 65.41], "LT": [171.27, 170.56, 228.69, 163.39]}


def intersect(first, second):
    """Intersect two sorted lists of disjoint half-open intervals."""
    j = 0
    for left, right, tag in first:
        while j < len(second) and second[j][1] <= left:
            j += 1
        k = j
        while k < len(second) and second[k][0] < right:
            a, b = second[k]
            if min(b, right) > max(a, left):
                yield max(a, left), min(b, right), tag
            k += 1


def ledger(rows):
    """Intersect each receive with a scanner interval and zero pending jobs."""
    earlier = describe(rows)
    issued, spans, start, cost, workers = [], [], {}, {}, defaultdict(list)
    edge = defaultdict(int)
    wait = {}
    slot = active = None
    for row in rows:
        name, kind, place, ns, _, _ = row.split()
        i, t = int(place), int(ns)
        if name == SCAN:
            if kind == "SlotGot":
                require(slot is None, "nested slot")
                slot = active = t
            elif kind == "InputWait":
                require(active is not None, "input outside scan")
                spans.append((active, t, len(issued)))
                active = None
            elif kind in ("InputGot", "InputEnd"):
                require(active is None, "stray input")
                active = t
            elif kind == "Issued":
                require(i == len(issued) and slot is not None and active is not None, "issue")
                spans.append((active, t, i))
                issued.append((slot, t))
                edge[t] += 1
                slot = active = None
        if name in WORKERS:
            if kind == "JobRecv":
                wait[name] = t
            elif kind in ("JobGot", "ThreadEnd"):
                workers[name].append((wait.pop(name), t))
                if kind == "JobGot":
                    edge[t] -= 1
            elif kind == "DecodeStart":
                start[i] = t
            elif kind == "DecodeEnd":
                cost[i] = t - start[i]
    require(len(issued) == len(cost) == N and set(workers) == WORKERS, "incomplete")
    empty = []
    pending = last_empty = 0
    for t, delta in sorted(edge.items()):
        if pending == 0 and delta > 0:
            empty.append((last_empty, t))
        pending += delta
        require(pending >= 0, "negative dispatch balance")
        if pending == 0 and delta < 0:
            last_empty = t
    require(pending == 0 and empty[-1][1] <= issued[-1][1], "final issue")
    eligible = list(intersect([r for r in spans if r[2] < N], empty))
    gaps = [r for ws in workers.values() for r in intersect(eligible, ws)]
    require(sum(b - a for a, b, _ in gaps) <= round(1e6 * earlier["empty"]), "receive cap")
    return gaps, issued, cost


def account(gaps, issued, cost, selected, half):
    """Charge complete quanta per contiguous window and each whole job at most once."""
    durations = []
    whole = set()
    for a, b, i in gaps:
        if i % 431 not in selected:
            continue
        s, e = issued[i]
        require(s <= a < b <= e, "gap outside the tagged slot")
        if half:
            a = max(a, (s + e + 1) // 2)
        if b <= a:
            continue
        durations.append(b - a)
        if b - a >= cost[i]:
            whole.add(i)
    fitted = [sum(d // (q * 1000) for d in durations) * q * 1000 for q in QUANTA]
    return [len(durations), len(whole), sum(cost[i] for i in whole), sum(durations), *fitted]


def main(root):
    """Read all live cells and check their earlier aggregate intersections."""
    score = json.loads((root / "outcome.txt").read_text())
    require("trace_withheld" not in score and score["mismatch_reproduced"], "trace")
    choices = (HERE / "selections.tsv").read_text().splitlines()[1:]
    changed = {int(r.split()[0]) for r in choices}
    require(len(changed) == 233 and N == 431 * 4, "witnesses")
    print(
        "round",
        "arm",
        "blocks",
        "start",
        "gaps",
        "whole",
        "whole_ms",
        "total_ms",
        *(f"q{q}_ms" for q in QUANTA),
        sep="\t",
    )
    for arm, totals in PREVIOUS.items():
        for n, target in enumerate(totals, 13):
            with gzip.open(root / f"{n}-{arm}.gz", "rt") as f:
                args = ledger(list(f))
            for name, subset in (("all", set(range(431))), ("changed", changed)):
                for half in (False, True):
                    gaps, whole, *times = account(*args, subset, half)
                    if name == "all" and not half:
                        require(round(times[1] / 1e6, 2) == target, "previous intersection")
                    print(
                        n,
                        arm,
                        name,
                        "half" if half else "now",
                        gaps,
                        whole,
                        *(f"{t / 1e6:.6f}" for t in times),
                        sep="\t",
                    )


if __name__ == "__main__":
    main(Path(sys.argv[1]))
