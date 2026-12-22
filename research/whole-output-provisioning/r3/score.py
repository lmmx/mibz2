#!/usr/bin/env python3
"""score.py growth ROWS | smoke ROWS EXPECTED | judge ROWS EXPECTED

`judge` applies README.md's rule to the i9 rows. Ratios are to arm `0`, paired by round: the
geometric mean and a 95% t interval. Exit 1 and `VOID` if any row fails its own checks.
"""

import json
import statistics as st
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "bench"))
from release_preflight import paired_ratio_ci  # noqa: E402

X4, DISTINCT, SMALL = "wikidata-x4", "wikidata-distinct-1200", "small-32"
WIKI = [X4, DISTINCT]
ORDERS = ["smallest first", "largest first", "mixed"]
GUARDS = [SMALL, "text-x8", "text", "random"]
REUSE = {"0", "api", "B", "S", "W", "SW", "BSW"}
GROW = "map"
LARGE = [*WIKI, "text-x8"]  # outputs of 64 MB and more, where fresh pages are most of the faults
WANT = {**dict.fromkeys([*WIKI, SMALL], REUSE), **dict.fromkeys(ORDERS, {"0", GROW, "roomy"})}
WANT |= dict.fromkeys(GUARDS[1:], {"0", "B"})


def lap(r: dict, n: int, *keys: str) -> float:
    return sum(c[k] for c in r["calls"] if c["lap"] == n for k in keys)


def later(r: dict, *keys: str) -> float:
    laps = sorted({c["lap"] for c in r["calls"]})[1:]
    return st.median(lap(r, n, *keys) for n in laps)


def total(r: dict) -> float:
    return sum(c["call_ms"] + c["free_ms"] for c in r["calls"]) + r["last_free_ms"]


def group(rows: list[dict]) -> dict:
    g: dict = defaultdict(dict)
    for r in rows:
        key = (r["round"], r["arm"])
        if key in g[r["build"], r["cell"]]:
            raise ValueError(f"two rows for {r['build']} {r['cell']} {key}")
        g[r["build"], r["cell"]][key] = r
    return g


def ratio(cell: dict, arm: str, f) -> tuple[float, float, float]:
    return against(cell, arm, "0", f)


def against(cell: dict, arm: str, base: str, f) -> tuple[float, float, float]:
    rounds = sorted({k[0] for k in cell})
    return paired_ratio_ci([f(cell[r, arm]) for r in rounds], [f(cell[r, base]) for r in rounds])


def show(t: tuple) -> str:
    return "{:.3f} [{:.3f}, {:.3f}]".format(*t)


def faults(rows: list[dict], expected: dict, workers: int | None) -> list[str]:
    """Why the run is void; empty if it is not. `workers` None: the dry run's forced route."""
    bad = []
    for r in rows:
        where = f"{r['build']} {r['cell']} {r['arm']} round {r['round']}"
        for c in r["calls"]:
            name = r["files"][c["file"]]
            if [c["out"], c["hash"]] != expected.get(name):
                bad.append(f"{where}: {name} is not libbzip2's bytes")
            if r["arm"] in (GROW, "roomy") and (c["epochs"] != 1 or c["copied"] or c["zeroed"]):
                bad.append(f"{where}: {name} took {c['epochs']} epochs or copied")
            if "B" in r["arm"] and r["cell"] != SMALL and c["epochs"] != 1:
                bad.append(f"{where}: the kept buffer did not fit")
            if r["arm"] == "api":
                continue
            first = c["lap"] == 0 and c["file"] == 0
            letters = r["arm"] in REUSE
            if (c["crewed"] > 0) != (letters and "W" in r["arm"]):
                bad.append(f"{where}: {c['crewed']} jobs on kept threads")
            if (c["warm"] > 0) != (letters and "S" in r["arm"] and not first):
                bad.append(f"{where}: {c['warm']} of {c['used']} decoders kept")
            if workers and r["cell"] in [*WIKI, *ORDERS] and c["used"] != workers:
                bad.append(f"{where}: {c['used']} workers decoded")
        if workers and (r["workers"] != workers or r["forced"] is not None):
            bad.append(f"{where}: {r['workers']} workers, forced {r['forced']}")
    try:
        g = group(rows)
    except ValueError as e:
        return [*bad, str(e)]
    for (b, cell), d in g.items():
        rounds = {k[0] for k in d}
        if set(d) != {(r, a) for r in rounds for a in WANT[cell]}:
            bad.append(f"{b} {cell}: a round is incomplete")
            continue
        # a kept buffer's later calls find their pages present; a new one's never do
        for (r, a), row in d.items():
            if len({c["lap"] for c in row["calls"]}) < 2 or cell not in [*LARGE, *ORDERS] or a == "0":
                continue
            share = later(row, "minflt") / max(1, later(d[r, "0"], "minflt"))
            keeps = "B" in a or a in (GROW, "roomy")
            if (share >= 0.5) if keeps else (share <= 0.5):
                bad.append(f"{b} {cell} {a} round {r}: {share:.2f} of arm 0's later page faults")
    return bad


def classify(g: dict) -> list[tuple[str, str, list[str]]]:
    """(question, class, reasons), from the default build alone."""
    call = lambda r: later(r, "call_ms")  # noqa: E731
    first = lambda r: lap(r, 0, "call_ms")  # noqa: E731
    rss = lambda r: r["hwm_kib"]  # noqa: E731
    d = {c: g["default", c] for c in WANT}
    out = []

    # 1. the staged route has to stand for production's
    why = [f"{c}: api {show(ratio(d[c], 'api', call))}" for c in WIKI]
    ok = all(0.97 <= ratio(d[c], "api", call)[0] <= 1.03 for c in WIKI)
    out.append(("staged route", "REPRESENTATIVE" if ok else "NOT REPRESENTATIVE", why))

    # 2. what the kept destination alone is worth on later calls
    b = {c: ratio(d[c], "B", call) for c in WIKI}
    p = {c: against(d[c], "B", "api", call) for c in WIKI}
    why = [f"{c}: repeat call {show(b[c])}; to decode_parallel itself {show(p[c])}" for c in WIKI]
    if any(x[1] > 1 for x in b.values()):
        cls = "SLOWER"
    elif all(x[2] < 1 and x[0] <= 0.97 for x in [*b.values(), *p.values()]):
        cls = "MATERIAL"
    elif all(x[2] < 1 for x in b.values()):
        cls = "SMALL"
    else:
        cls = "NOT ESTABLISHED"
    guards = []
    for c in WIKI:
        x = ratio(d[c], "B", first)
        if x[1] > 1:
            guards.append(f"{c}: first call slower, {show(x)}")
    for c in [*WIKI, *GUARDS]:
        x, m = ratio(d[c], "B", call), ratio(d[c], "B", rss)
        if c in GUARDS and x[1] > 1 and x[0] > 1.03:
            guards.append(f"{c}: repeat call slower, {show(x)}")
        if m[0] > 1.02:
            guards.append(f"{c}: peak RSS {m[0]:.3f}")
    out.append(("kept destination", cls + (" WITH GUARDS" if guards else ""), why + guards))

    # 3. different files in sequence, every allocation, growth and free charged
    t = {o: ratio(d[o], GROW, total_first) for o in ORDERS}
    why = [f"{o}: first lap {show(t[o])}" for o in ORDERS]
    guards = []
    for o in ORDERS:
        x, m = ratio(d[o], GROW, lambda r: r["calls"][0]["call_ms"]), ratio(d[o], GROW, rss)
        if x[1] > 1:
            guards.append(f"{o}: first call slower, {show(x)}")
        if m[0] > 1.02:
            guards.append(f"{o}: peak RSS {m[0]:.3f}")
    if any(x[1] > 1 for x in t.values()):
        cls = "SLOWER"
    elif all(x[2] < 1 for x in t.values()):
        cls = "HOLDS"
    else:
        cls = "NOT ESTABLISHED"
    out.append(("growing sequence", cls + (" WITH GUARDS" if guards else ""), why + guards))
    return out


def total_first(r: dict) -> float:
    """The first lap, plus the final free: what a caller pays to decode each file once."""
    return lap(r, 0, "call_ms", "free_ms") + r["last_free_ms"]


def tables(g: dict) -> None:
    for (b, c), d in sorted(g.items()):
        rounds = sorted({k[0] for k in d})
        arms = [a for a in d_order(d)]
        seq = c in ORDERS
        print(f"\n### {c}, {b} build, {len(rounds)} rounds\n")
        a1, a2 = ("lap 1 total", "lap 2 total") if seq else ("first call", "repeat call")
        print(
            f"| arm | {a1} ms | ratio | {a2} ms | ratio | with frees | process wall | CPU | sys ms | faults | peak RSS MiB | idle RSS MiB | others |"
        )
        print("|---|--:|---|--:|---|---|---|---|--:|--:|--:|--:|--:|")
        many = len({x["lap"] for x in d[rounds[0], "0"]["calls"]}) > 1
        f1 = total_first if seq else (lambda r: lap(r, 0, "call_ms"))
        f2 = (lambda r: later(r, "call_ms", "free_ms")) if seq else (lambda r: later(r, "call_ms"))
        if not many:
            f2 = lambda r: float("nan")  # noqa: E731
        for a in arms:
            v = [d[r, a] for r in rounds]
            med = lambda f: st.median(map(f, v))  # noqa: E731
            q = lambda f: show(ratio(d, a, f)) if a != "0" else "1"  # noqa: E731
            faulted = lambda r: sum(x["minflt"] for x in r["calls"])  # noqa: E731
            cells = [a, f"{med(f1):.1f}", q(f1), f"{med(f2):.1f}", q(f2) if many else "", q(total)]
            cells += [q(lambda r: r["wall_ms"]), q(lambda r: r["cpu_ms"])]
            cells += [f"{med(lambda r: sum(x['sys_ms'] for x in r['calls'])):.0f}"]
            cells += [f"{med(faulted):.0f}", f"{max(x['hwm_kib'] for x in v) / 1024:.0f}"]
            cells += [f"{med(lambda r: r['calls'][-1]['idle_rss_kib']) / 1024:.0f}"]
            cells += [f"{med(lambda r: r['others_busy']):.2f}"]
            print("| " + " | ".join(cells) + " |")


def d_order(d: dict) -> list[str]:
    order = ["0", "api", "B", "S", "W", "SW", "BSW", "resize", "copy", "replace", "map", "roomy"]
    have = {k[1] for k in d}
    return [a for a in order if a in have]


def growth(g: dict) -> None:
    """PREDICTIONS.md part A's selection rule."""
    tables(g)
    print("\n| arm | geometric mean of six total ratios | worst peak RSS | eligible |\n|---|--:|--:|---|")
    best = {}
    for a in ("resize", "copy", "replace", "map", "roomy"):
        t = [ratio(g[b, o], a, total) for b in ("default", "jcc32") for o in ORDERS]
        m = max(
            ratio(g[b, o], a, lambda r: r["hwm_kib"])[0]
            for b in ("default", "jcc32")
            for o in ORDERS
        )
        mean = st.geometric_mean(x[0] for x in t)
        wins = sum(x[2] < 1 for x in t[:3])
        ok = a != "roomy" and m <= 1.05 and wins >= 2
        if ok:
            best[a] = mean
        print(f"| {a} | {mean:.3f} | {m:.3f} | {'yes' if ok else 'no'} ({wins} of 3 orders) |")
    print("\nSelected:", min(best, key=best.get) if best else "none")


def main() -> None:
    mode = sys.argv[1]
    rows = [json.loads(x) for x in Path(sys.argv[2]).read_text().splitlines() if x.strip()]
    if mode == "growth":
        return growth(group(rows))
    expected = json.loads(Path(sys.argv[3]).read_text())
    bad = faults(rows, expected, 10 if mode == "judge" else None)
    g = group(rows) if not bad else {}
    if mode == "judge" and not bad:
        want = {("default", c) for c in WANT} | {("jcc32", c) for c in [*WIKI, *ORDERS]}
        if set(g) != want:
            bad.append("cells are missing or unknown")
        bad += [
            f"{k}: {n} rounds"
            for k, d in g.items()
            if (n := len({x[0] for x in d})) != (12 if k[0] == "default" else 8)
        ]
    if bad:
        print("VOID")
        print("\n".join(f"- {x}" for x in bad[:20]))
        sys.exit(1)
    if mode == "smoke":
        print(f"{len(rows)} rows: bytes, arms and pairs valid")
        return
    for q, cls, why in classify(g):
        print(f"{q}: {cls}")
        print("\n".join(f"- {x}" for x in why))
    print("\nThe default build decides. The 32-byte-aligned build is reported and never decides.")
    tables(g)
    for c in WIKI:
        d = g["default", c]
        n = sorted({k[0] for k in d})
        save = {
            a: st.median(later(d[r, "0"], "call_ms") - later(d[r, a], "call_ms") for r in n)
            for a in ("B", "S", "W", "SW", "BSW")
        }
        print(f"\n{c}, ms saved a repeat call: " + ", ".join(f"{a} {v:.1f}" for a, v in save.items()))


if __name__ == "__main__":
    main()
