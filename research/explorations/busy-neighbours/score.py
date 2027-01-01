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
        k, how = (r["arm"], r["file"]), PLAN["arms"][r["arm"]]
        if r["round"] in cpu.setdefault(k, {}) or len(r["cpu"]) != PLAN["calls"][str(how["threads"])]:
            raise SystemExit(f"VOID: {k} round {r['round']} is there twice or lacks a call")
        if r["route"] != how["route"]:
            raise SystemExit(f"VOID: {k} ran {r['route']}, not {how['route']}")
        if how["beside"]:
            due = PLAN["beside_busy"][how["beside"]]
            if not (r["beside_alive"] and r["beside_busy"] >= 0.9 * due):
                raise SystemExit(f"VOID: {k} round {r['round']}: its neighbours kept {r['beside_busy']:.2f} processors busy, not {due:.2f}")
            if how["beside"] == "decode" and r["beside_route"] != PLAN["beside_route"]:
                raise SystemExit(f"VOID: {k}: its neighbour ran {r['beside_route']}, not {PLAN['beside_route']}")
        cpu[k][r["round"]] = statistics.median(r["cpu"])
        busy.setdefault(k, {})[r["round"]] = sum(r["cpu"]) / sum(r["ms"])
    rounds = sorted({r["round"] for r in rows})
    if set(cpu) != {(a, f) for a in PLAN["arms"] for f in PLAN["files"]} or any(sorted(v) != rounds for v in cpu.values()):
        raise SystemExit("VOID: a round lacks a cell")
    cells = [cell(cpu, busy, rounds, f) for f in PLAN["files"]]
    got = {c["file"]: c["which"] for c in cells}
    each = "; ".join(f"{f} {w}" for f, w in got.items())
    verdict = f"VOID ({each})" if any(w.startswith("VOID") for w in got.values()) else cells[0]["which"] if len(set(got.values())) == 1 else f"THE FILES DISAGREE ({each})"
    return {"schema": 1, "verdict": verdict, "cells": cells}


def cell(cpu: dict, busy: dict, rounds: list[int], file: str) -> dict:
    def over(arm, base, rs):
        return statistics.mean(cpu[arm, file][i] for i in rs) / statistics.mean(cpu[base, file][i] for i in rs) - 1

    def share(arm, rs):
        rise = over("ten", "five", rs)
        return over(arm, "five", rs) / rise if rise > 0.01 else 0.0

    def both(value):
        return {"value": value(rounds), "interval": interval(rounds, value)}

    c = {"file": file, "cpu_ms": {a: statistics.mean(cpu[a, file].values()) for a in PLAN["arms"]}, "busy": {a: statistics.mean(busy[a, file].values()) for a in PLAN["arms"]},
         "over_five": {a: both(lambda rs: over(a, "five", rs)) for a in PLAN["arms"]},  # noqa: B023
         "share": {a: both(lambda rs: share(a, rs)) for a in ("five beside spinning", "five beside a decode")},  # noqa: B023
         "pinning": both(lambda rs: over("ten, unpinned", "ten", rs)), "stream_beside_a_decode": both(lambda rs: over("four beside a decode", "four", rs))}
    return c | {"which": which(c)}


def which(c: dict) -> str:
    lo, hi = c["pinning"]["interval"]
    if lo > PLAN["same_pct"] / 100 or hi < -PLAN["same_pct"] / 100:
        return "VOID: pinning changed the work"
    if c["over_five"]["ten"]["interval"][0] <= PLAN["least_rise_pct"] / 100:
        return "NOT REPRODUCED"
    lo, hi = c["share"]["five beside a decode"]["interval"]
    least, most = PLAN["bounds"]
    return "NEIGHBOURS" if lo >= most else "THE PATH" if hi <= least else "BOTH, OR NOT TOLD APART"


def report(s: dict) -> str:
    def pct(x, sign="+"):
        lo, hi = x["interval"]
        return f"{100 * x['value']:{sign}.1f}% [{100 * lo:{sign}.1f}, {100 * hi:{sign}.1f}]"

    t = [s["verdict"]]
    for c in s["cells"]:
        t += ["", f"{c['file']}: {c['which']}"]
        for a, ms in c["cpu_ms"].items():
            t.append(f"  {a:22} {PLAN['arms'][a]['route']:7} {ms:7.1f} ms of processor time, {c['busy'][a]:.2f} busy, {pct(c['over_five'][a])} over five" + (f", {pct(c['share'][a], '')} of the rise" if a in c["share"] else ""))
        t += [f"  ten unpinned over ten: {pct(c['pinning'])}; the stream decoder beside a decode, over itself alone: {pct(c['stream_beside_a_decode'])}"]
    return "\n".join(t) + "\n"


def main(run: Path) -> str:
    s = score([json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()])
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (run / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
    print((Path(sys.argv[1]) / "report.txt").read_text())
