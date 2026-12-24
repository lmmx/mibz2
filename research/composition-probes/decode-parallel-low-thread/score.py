#!/usr/bin/env python3
"""score.py smoke|judge ROWS ERRORS EXPECTED: README.md's rules, frozen before the run.

Prints a verdict for each placement and one for the run. Exit 1 and `VOID` if a row fails its checks.
"""

import json
import math
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import run  # noqa: E402

T95 = {5: 2.571, 7: 2.365, 11: 2.201, 23: 2.069}
ROUNDS, GUARD_ROUNDS = 12, 24
GAIN, TEXT, SECOND, FIRST = 0.97, 1.015, 1.05, 1.0
RSS, RSS_MIB, LATE, GUARD = 1.10, 16, 2.0, 1.01


def first(r: dict) -> float:
    return r["calls"][0]["call_ms"]


def each(r: dict) -> float:
    """A call and the freeing of its output, over every call of the process"""
    return st.mean(c["call_ms"] + c["free_ms"] for c in r["calls"])


def hwm(r: dict) -> float:
    return r["hwm_kib"] / 1024


def ratio(d: dict, f, a: str = "pool", b: str = "shipped") -> tuple[float, float, float]:
    """The geometric mean of the rounds' ratios a / b, and its 95% interval"""
    v = [math.log(f(d[k][a]) / f(d[k][b])) for k in sorted(d)]
    m = st.mean(v)
    h = T95[len(v) - 1] * st.stdev(v) / len(v) ** 0.5 if len(v) > 2 else 0.0
    return math.exp(m), math.exp(m - h), math.exp(m + h)


def show(x: tuple) -> str:
    return f"{x[0]:.3f} [{x[1]:.3f}, {x[2]:.3f}]"


def group(rows: list[dict]) -> dict:
    g: dict = defaultdict(lambda: defaultdict(dict))
    for r in rows:
        cell = r["cell"] + (", aligned build" if r["build"] == "jcc32" else "")
        g[r["placement"], cell][r["round"]][r["arm"]] = r
    return g


def planned(mode: str) -> dict:
    if mode != "judge":
        return run.plan("smoke")
    aligned = {(p, f"{c}, aligned build"): v for (p, c), v in run.plan("jcc32").items()}
    return run.plan("i9") | run.plan("guards") | aligned


def faults(rows: list[dict], errors: list[dict], expected: dict, mode: str) -> list[str]:
    bad, cells = [], planned(mode)
    late: dict = {}
    for r in rows:
        where = f"{r['placement']} {r['cell']} {r['arm']} round {r['round']}"
        for c in r["calls"]:
            if r["cell"].endswith("damaged"):
                if c["out"] or late.setdefault(r["cell"], c["hash"]) != c["hash"]:
                    bad.append(f"{where}: not the same error")
            elif [c["out"], c["hash"]] != expected.get(r["files"][c["file"]]):
                bad.append(f"{where}: {r['files'][c['file']]} is not libbzip2's bytes")
        if r["threads"] != int(r["placement"][1:]):
            bad.append(f"{where}: {r['threads']} threads")
        if mode == "judge" and r["shared"]:
            bad.append(f"{where}: the dispatch was chosen, not found")
    g = group(rows)
    if set(g) != set(cells):
        bad.append(f"cells differ from the plan: {sorted(set(g) ^ set(cells))}")
    for (p, c), by in g.items():
        n = GUARD_ROUNDS if p in run.GUARDS else ROUNDS
        if mode == "judge" and sorted(by) != list(range(n)):
            bad.append(f"{p} {c}: rounds {sorted(by)}")
        for k, arms in by.items():
            if (p, c) in cells and sorted(arms) != sorted(cells[p, c][0]):
                bad.append(f"{p} {c} round {k}: arms {sorted(arms)}")
    want = {(p, b) for p in run.ADMITTED + run.GUARDS for b in ("base", "pool")}
    if {(e["placement"], e["build"]) for e in errors} != want or len(errors) != len(want):
        bad.append("the damaged inputs were not run once at every placement in both builds")
    return bad


def parity(errors: list[dict]) -> list[str]:
    """Placements where a damaged input gave the two builds different results"""
    d = {(e["placement"], e["build"]): (e["cases"], e["errors"], e["digest"]) for e in errors}
    return [p for p in run.ADMITTED + run.GUARDS if d[p, "base"] != d[p, "pool"]]


def placement(g: dict, p: str) -> list[str]:
    """Why `p` fails: nothing if it passes"""
    why = []
    for q, c in g:
        if q != p:
            continue
        d = g[q, c]
        c = c.removesuffix(", aligned build")
        t, f, m = ratio(d, each), ratio(d, first), ratio(d, hwm)
        grown = st.median(hwm(x["pool"]) - hwm(x["shipped"]) for x in d.values())
        if c in run.WIKI:
            if not (t[2] < 1 and t[0] <= GAIN):
                why.append(f"{c}: {show(t)}, not a gain of 3%")
            if f[1] > FIRST:
                why.append(f"{c}, first call: {show(f)}")
        elif c.endswith("damaged"):
            if t[0] > LATE:
                why.append(f"{c}: {show(t)}")
            continue
        elif t[1] > 1 and t[0] > (TEXT if c == "text" else SECOND):
            why.append(f"{c}: {show(t)}")
        if m[0] > RSS and grown > RSS_MIB:
            why.append(f"{c}, peak memory: {show(m)}, {grown:+.0f} MiB")
    return why


def guard(g: dict) -> tuple[str, list[str]]:
    """The routes the change leaves alone"""
    cls, why = "UNCHANGED", []
    for (p, c), d in g.items():
        if p not in run.GUARDS:
            continue
        t = ratio(d, each)
        if t[1] > 1 and t[0] > GUARD:
            cls = "SLOWER"
        elif cls == "UNCHANGED" and c in run.WIKI and t[2] > 1 + 2 * (GUARD - 1):
            cls = "UNCLEAR"
        why.append(f"{p} {c}: {show(t)}")
    return cls, why


def main() -> None:
    mode = sys.argv[1]
    rows, errors = ([json.loads(x) for x in Path(a).open()] for a in sys.argv[2:4])
    bad = faults(rows, errors, json.loads(Path(sys.argv[4]).read_text()), mode)
    if bad:
        print("VOID\n" + "\n".join(f"- {b}" for b in bad[:40]))
        sys.exit(1)
    g = group(rows)
    differ = parity(errors)
    print(f"damaged inputs: {'the same results at every placement' if not differ else 'DIFFERENT at ' + ', '.join(differ)}")  # fmt: skip
    if mode == "smoke":
        print(f"{len(rows)} rows, none void")
        sys.exit(bool(differ))
    passed = []
    for p in run.ADMITTED:
        why = placement(g, p)
        print(f"{p}: {'FAIL' if why else 'PASS'}")
        for w in why:
            print(f"- {w}")
        passed += [p] * (not why)
    cls, why = guard(g)
    print(f"routes left alone: {cls}")
    for w in why:
        print(f"- {w}")
    if differ or cls != "UNCHANGED" or not passed:
        print(f"\nHOLD (passing placements: {', '.join(passed) or 'none'})")
    else:
        print(f"\nADMIT({', '.join(passed)})")
    print("\n| placement | input | shipped, ms | pool / shipped | first call | process wall | process CPU | peak memory | its MiB | pool / reader |")  # fmt: skip
    print("|---|---|" + "--:|" * 8)
    for p, c in sorted(g, key=lambda k: ((run.ADMITTED + run.GUARDS).index(k[0]), k[1])):
        d = g[p, c]
        q = lambda f, *a, d=d: show(ratio(d, f, *a))  # noqa: E731
        med = lambda f, a, d=d: st.median(f(x[a]) for x in d.values())  # noqa: E731
        reader = q(each, "pool", "reader") if "reader" in planned("judge")[p, c][0] else ""
        print(f"| {p} | {c} | {med(each, 'shipped'):.1f} | {q(each)} | {q(first)} | {q(lambda r: r['wall_ms'])}"
              f" | {q(lambda r: r['cpu_ms'])} | {q(hwm)} | {med(hwm, 'pool'):.0f} | {reader} |")  # fmt: skip


if __name__ == "__main__":
    main()
