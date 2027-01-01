#!/usr/bin/env python3
"""The frozen scoring of the cache-or-traffic run (README.md, "What the run decides"): score.py RUN_FOLDER"""
import json
import random
import statistics
import sys
from pathlib import Path

PLAN = json.loads((Path(__file__).resolve().parent / "plan.json").read_text())
DRAWS = 4000
ARMS = PLAN["arms"]
COUNTS = ("reads", "writes", "l3_hit", "l3_miss")


def interval(rounds: list[int], value) -> list[float]:
    rng = random.Random(20270105)
    s = sorted(value([rng.choice(rounds) for _ in rounds]) for _ in range(DRAWS))
    return [s[int(0.025 * (DRAWS - 1))], s[int(0.975 * (DRAWS - 1))]]


def at(points: list[tuple[float, float]], x: float) -> float | None:
    """the line through the points at x, or None beyond the last of them"""
    p = sorted(points)
    if x > p[-1][0]:
        return None
    for (a, u), (b, v) in zip(p, p[1:]):
        if x <= b:
            return v if b == a else u + (v - u) * max(0.0, x - a) / (b - a)
    return p[-1][1]


def cells(rows: list[dict]) -> tuple[dict, list[int]]:
    """each arm's processor time, shared-cache misses a call and machine traffic in GB/s, by file and round"""
    got: dict = {}
    for r in rows:
        k = (r["arm"], r["file"])
        where = f"{k} round {r['round']}"
        if r["round"] in got.setdefault(k, {}) or len(r["calls"]) != PLAN["calls"]:
            raise SystemExit(f"VOID: {where} is there twice or lacks a call")
        if any(c["route"] != PLAN["route"] for c in r["calls"]) or ARMS[r["arm"]]["kind"] == "decode" and r["beside_route"] != PLAN["route"]:
            raise SystemExit(f"VOID: {where}: another decoder than {PLAN['route']}")
        if any(c[n] is None for c in [*r["calls"], r["probe"]] for n in COUNTS):
            raise SystemExit(f"VOID: {where}: a counter is missing or did not count all the time")
        if ARMS[r["arm"]]["kind"] and not (r["beside_alive"] and r["beside_busy"] >= PLAN["least_busy"]):
            raise SystemExit(f"VOID: {where}: its neighbours ended or kept only {r['beside_busy']:.2f} processors busy")
        ms = sum(c["ms"] for c in r["calls"])
        got[k][r["round"]] = {
            "cpu": statistics.median(c["cpu"] for c in r["calls"]), "miss": statistics.mean(c["l3_miss"] for c in r["calls"]),
            "traffic": sum(c["reads"] + c["writes"] for c in r["calls"]) / ms / 1e6, "probe": (r["probe"]["reads"] + r["probe"]["writes"]) / r["probe"]["ms"] / 1e6}
    rounds = sorted({r["round"] for r in rows})
    if set(got) != {(a, f) for a in ARMS for f in PLAN["files"]} or any(sorted(v) != rounds for v in got.values()):
        raise SystemExit("VOID: a round lacks a cell")
    return got, rounds


def score(rows: list[dict]) -> dict:
    got, rounds = cells(rows)
    files = [file_score({a: got[a, f] for a in ARMS}, rounds, f) for f in PLAN["files"]]
    which = {c["file"]: c["which"] for c in files}
    verdict = files[0]["which"] if len(set(which.values())) == 1 else "THE FILES DISAGREE (" + "; ".join(f"{f} {w}" for f, w in which.items()) + ")"
    return {"schema": 1, "verdict": verdict, "cells": files}


def file_score(got: dict, rounds: list[int], file: str) -> dict:
    def mean(arm, what, rs):
        return statistics.mean(got[arm][i][what] for i in rs)

    def rise(arm, rs):
        return mean(arm, "cpu", rs) / mean("alone", "cpu", rs) - 1

    def matched(kind, by, of, rs):
        """`of` where the `kind` arms have as much of `by` as the decode gives, over what the decode gives of it"""
        arms = ["alone", *(a for a, how in ARMS.items() if how["kind"] == kind)]
        value = (lambda a: rise(a, rs)) if of == "rise" else lambda a: mean(a, of, rs) - mean("alone", of, rs)
        got_ = at([(mean(a, by, rs), value(a)) for a in arms], mean("decode", by, rs))
        return None if got_ is None or value("decode") <= 0 else got_ / value("decode")

    def both(value):
        v = value(rounds)
        if v is None:
            return None
        missing = []

        def draw(rs):
            x = value(rs)
            if x is None:
                missing.append(rs)
            return float("inf") if x is None else x
        ends = interval(rounds, draw)
        return None if len(missing) > 0.025 * DRAWS else {"value": v, "interval": ends}

    idle = mean("alone", "probe", rounds)
    c = {"file": file, "arms": {a: {w: mean(a, w, rounds) for w in ("cpu", "miss", "traffic", "probe")} | {"rise": both(lambda rs: rise(a, rs))} for a in ARMS},  # noqa: B023
         "cache": both(lambda rs: matched("hold", "miss", "rise", rs)), "traffic": both(lambda rs: matched("move", "traffic", "rise", rs)),
         "small_hold": both(lambda rs: rise("hold 1", rs) / rise("decode", rs) if rise("decode", rs) > 0.01 else None),
         "move_misses": both(lambda rs: matched("move", "traffic", "miss", rs)),
         "hold_traffic": max(mean(a, "probe", rounds) for a, how in ARMS.items() if how["kind"] == "hold") - idle}
    return c | {"which": which(c)}


def which(c: dict) -> str:
    least, most = PLAN["bounds"]
    if c["arms"]["decode"]["rise"]["interval"][0] <= PLAN["least_rise_pct"] / 100:
        return "NOT REPRODUCED"
    # each half stands only if its neighbour loads its own resource and not the other
    cache = c["cache"] if c["hold_traffic"] <= PLAN["hold_traffic_gb_s"] and c["small_hold"] and c["small_hold"]["interval"][1] <= least else None
    traffic = c["traffic"] if c["move_misses"] and c["move_misses"]["interval"][1] <= least else None
    if cache is None or traffic is None:
        return "NOT SEPARATED: " + " and ".join(n for n, x in (("cache", cache), ("traffic", traffic)) if x is None)
    enough = [n for n, x in (("CACHE SPACE", cache), ("TRAFFIC", traffic)) if x["interval"][0] >= most]
    if len(enough) == 2:
        return "EITHER IS ENOUGH"
    if enough:
        return enough[0]
    return "NEITHER ALONE" if max(cache["interval"][1], traffic["interval"][1]) <= least else "NOT TOLD APART"


def report(s: dict) -> str:
    def pct(x, sign="+"):
        if x is None:
            return "not covered"
        lo, hi = x["interval"]
        return f"{100 * x['value']:{sign}.1f}% [{100 * lo:{sign}.1f}, {100 * hi:{sign}.1f}]"

    t = [s["verdict"]]
    for c in s["cells"]:
        t += ["", f"{c['file']}: {c['which']}"]
        for a, v in c["arms"].items():
            t.append(f"  {a:8} {v['cpu']:7.1f} ms of processor time, {pct(v['rise'])} over alone; {v['miss'] / 1e6:6.2f} million shared-cache misses, {v['traffic']:5.1f} GB/s in all, {v['probe']:5.1f} GB/s before it starts")
        t += [f"  of the decode's rise: {pct(c['cache'], '')} at its misses, by holding cache; {pct(c['traffic'], '')} at its traffic, by moving memory",
              f"  checks: the holders move {c['hold_traffic']:.2f} GB/s at most; 1 MiB held gives {pct(c['small_hold'], '')} of the rise; the movers give {pct(c['move_misses'], '')} of the decode's added misses"]
    return "\n".join(t) + "\n"


def main(folder: Path) -> str:
    s = score([json.loads(x) for x in (folder / "rows.jsonl").read_text().splitlines()])
    (folder / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (folder / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
