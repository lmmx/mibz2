#!/usr/bin/env python3
"""The frozen scoring of the busy-neighbours run (README.md, "What the run decides"): score.py RUN_FOLDER"""
import json
import random
import statistics
import sys
from pathlib import Path

PLAN = json.loads((Path(__file__).resolve().parent / "plan.json").read_text())
DRAWS = 4000


def interval(rounds: list[int], value) -> list[float]:
    rng = random.Random(20270104)
    s = sorted(value([rng.choice(rounds) for _ in rounds]) for _ in range(DRAWS))
    return [s[int(0.025 * (DRAWS - 1))], s[int(0.975 * (DRAWS - 1))]]


def score(rows: list[dict]) -> dict:
    cpu: dict = {}
    busy: dict = {}
    for r in rows:
        k, how = (r["contract"], r["arm"], r["file"]), PLAN["arms"][r["arm"]]
        if r["round"] in cpu.setdefault(k, {}) or len(r["cpu"]) != PLAN["calls"][str(how["threads"])]:
            raise SystemExit(f"VOID: {k} round {r['round']} is there twice or lacks a call")
        if how["beside"] and not (r["beside_alive"] and r["beside_busy"] >= 0.9 * PLAN["beside_busy"][how["beside"]]):
            raise SystemExit(f"VOID: {k} round {r['round']}: its neighbours kept {r['beside_busy']:.2f} processors busy, not {PLAN['beside_busy'][how['beside']]:.2f}")
        cpu[k][r["round"]] = statistics.median(r["cpu"])
        busy.setdefault(k, {})[r["round"]] = sum(r["cpu"]) / sum(r["ms"])
    rounds = sorted({r["round"] for r in rows})
    due = {(c, a, f) for c, arms in PLAN["cells"].items() for a in arms for f in PLAN["files"]}
    if set(cpu) != due or any(sorted(v) != rounds for v in cpu.values()):
        raise SystemExit("VOID: a round lacks a cell")
    cells = []
    for contract, arms in PLAN["cells"].items():
        for file in PLAN["files"]:
            def over(arm, rs):
                mean = lambda a: statistics.mean(cpu[contract, a, file][i] for i in rs)  # noqa: B023, E731
                return mean(arm) / mean("four") - 1

            def share(arm, rs):
                rise = over("ten", rs)  # noqa: B023
                return over(arm, rs) / rise if rise > 0.01 else 0.0  # noqa: B023

            beside = [a for a in arms if PLAN["arms"][a]["beside"]]
            cells.append({
                "contract": contract, "file": file,
                "cpu_ms": {a: statistics.mean(cpu[contract, a, file].values()) for a in arms}, "busy": {a: statistics.mean(busy[contract, a, file].values()) for a in arms},
                "over_four_pct": {a: 100 * over(a, rounds) for a in arms}, "over_four_interval": {a: [100 * x for x in interval(rounds, lambda rs: over(a, rs))] for a in arms},  # noqa: B023
                "share": {a: share(a, rounds) for a in beside}, "share_interval": {a: interval(rounds, lambda rs: share(a, rs)) for a in beside}})  # noqa: B023
            cells[-1]["which"] = which(cells[-1])
    got = {c["file"]: c["which"] for c in cells if c["contract"] == PLAN["judged"]}
    each = "; ".join(f"{f} {w}" for f, w in got.items())
    verdict = f"VOID ({each})" if any(w.startswith("VOID") for w in got.values()) else next(iter(got.values())) if len(set(got.values())) == 1 else f"THE FILES DISAGREE ({each})"
    return {"schema": 1, "verdict": verdict, "cells": cells}


def which(c: dict) -> str:
    open_ = c["over_four_pct"].get("four, idle cores open", 0.0)
    if abs(open_) > PLAN["same_pct"]:
        return "VOID: pinning changed the work"
    if c["over_four_interval"]["ten"][0] <= PLAN["least_rise_pct"]:
        return "NOT REPRODUCED"
    lo, hi = c["share_interval"]["four beside a decode"]
    least, most = PLAN["bounds"]
    return "NEIGHBOURS" if lo >= most else "THE PATH" if hi <= least else "BOTH, OR NOT TOLD APART"


def report(s: dict) -> str:
    t = [s["verdict"]]
    for c in s["cells"]:
        t += ["", f"{c['contract']} {c['file']}: {c['which']}"]
        for a, ms in c["cpu_ms"].items():
            lo, hi = c["over_four_interval"][a]
            t.append(f"  {a:24} {ms:7.1f} ms of processor time, {c['busy'][a]:.2f} busy, {c['over_four_pct'][a]:+5.1f}% [{lo:+.1f}, {hi:+.1f}]"
                     + (f", {100 * c['share'][a]:.0f}% of the rise [{100 * c['share_interval'][a][0]:.0f}, {100 * c['share_interval'][a][1]:.0f}]" if a in c["share"] else ""))
    return "\n".join(t) + "\n"


def main(run: Path) -> str:
    s = score([json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()])
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (run / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
    print((Path(sys.argv[1]) / "report.txt").read_text())
