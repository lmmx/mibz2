#!/usr/bin/env python3
"""The frozen scoring of the cache-or-traffic run (README.md, "What the run decides"): score.py RUN_FOLDER"""
import functools
import json
import random
import statistics
import sys
from pathlib import Path

PLAN = json.loads((Path(__file__).resolve().parent / "plan.json").read_text())
DRAWS = 4000
ARMS = PLAN["arms"]
COUNTS = ("reads", "writes", "l3_hit", "l3_miss", "beside_miss")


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


def covers(rows: list[dict]) -> dict[int, float]:
    """by round: what the holders' own miss count sees of what a holder too large for the cache reads from memory"""
    got: dict = {}
    for r in rows:
        if r["round"] in got or any(r["probe"][n] is None for n in COUNTS) or not r["probe"]["reads"]:
            raise SystemExit(f"VOID: round {r['round']}: the holders' miss count was checked twice, or could not be")
        got[r["round"]] = min(1.0, 64 * r["probe"]["beside_miss"] / r["probe"]["reads"])
    return got


def cells(rows: list[dict]) -> tuple[dict, list[int]]:
    """each arm's processor time, shared-cache misses a call and machine traffic in GB/s, by file and round"""
    cover = covers([r for r in rows if r["arm"] == "cover"])
    if not cover or statistics.mean(cover.values()) < PLAN["least_cover"]:
        raise SystemExit("VOID: the holders' miss count sees too little of what they read from memory")
    rows = [r for r in rows if r["arm"] != "cover"]
    if set(cover) != {r["round"] for r in rows}:
        raise SystemExit("VOID: a round lacks the check of the holders' miss count")
    seen = statistics.mean(cover.values())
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
            "traffic": sum(c["reads"] + c["writes"] for c in r["calls"]) / ms / 1e6, "beside": 64 * sum(c["beside_miss"] for c in r["calls"]) / ms / 1e6 / seen,
            "probe": (r["probe"]["reads"] + r["probe"]["writes"]) / r["probe"]["ms"] / 1e6}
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

    def level(kind, by, value, rs):
        """`value` of the `kind` arms where they have as much of `by` as the decode gives"""
        return at([(mean(a, by, rs), value(a)) for a in ["alone", *(a for a, how in ARMS.items() if how["kind"] == kind)]], mean("decode", by, rs))

    def added(what, rs):
        return lambda a: mean(a, what, rs) - mean("alone", what, rs)

    def parts(rs):
        return once(tuple(rs)) or {}

    @functools.cache  # (`interval` gives every quantity the same draws)
    def once(rs):
        """each half's share of the decode's rise as measured, what leaks into it, and the share with the leaks taken out"""
        whole, moved, missed = rise("decode", rs), added("traffic", rs)("decode"), added("miss", rs)("decode")
        if min(whole - 0.01, moved, missed) <= 0:
            return None
        hold, move = (None if x is None else x / whole for x in (level("hold", "miss", lambda a: rise(a, rs), rs), level("move", "traffic", lambda a: rise(a, rs), rs)))
        back, took = level("hold", "miss", lambda a: mean(a, "beside", rs), rs), level("move", "traffic", added("miss", rs), rs)
        out = {"hold": hold, "move": move, "small_hold": max(0.0, rise("hold 1", rs) / whole), "hold_refetch": None if back is None else max(0.0, back) / moved, "move_misses": None if took is None else max(0.0, took) / missed,
               "hold_traffic_all": None if hold is None else level("hold", "miss", added("traffic", rs), rs) / moved}
        # (the other half's share as measured, which is the larger one, so both err towards not telling the two apart)
        out["cache"] = None if hold is None or move is None else hold - out["small_hold"] - out["hold_refetch"] * max(0.0, move)
        out["traffic"] = None if hold is None or move is None else move - out["move_misses"] * max(0.0, hold)
        return out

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

    def sides(kind, by):
        x = mean("decode", by, rounds)
        arms = sorted((mean(a, by, rounds), a) for a in ["alone", *(a for a, how in ARMS.items() if how["kind"] == kind)])
        return [max((v, a) for v, a in arms if v <= x)[1] if arms[0][0] <= x else None, min((v, a) for v, a in arms if v >= x)[1] if arms[-1][0] >= x else None]

    part = {n: both(lambda rs: parts(rs).get(n)) for n in ("cache", "traffic", "hold", "move", "small_hold", "hold_refetch", "move_misses", "hold_traffic_all")}  # noqa: B023
    before = both(lambda rs: level("hold", "miss", added("probe", rs), rs))
    c = {"file": file, "arms": {a: {w: mean(a, w, rounds) for w in ("cpu", "miss", "traffic", "beside", "probe")} | {"rise": both(lambda rs: rise(a, rs))} for a in ARMS},  # noqa: B023
         **part, "hold_traffic": before, "between": {"hold": sides("hold", "miss"), "move": sides("move", "traffic")}}
    return c | {"which": which(c)}


def which(c: dict) -> str:
    least, most = PLAN["bounds"]
    if c["arms"]["decode"]["rise"]["interval"][0] <= PLAN["least_rise_pct"] / 100:
        return "NOT REPRODUCED"

    def small(name, most_=least):
        return c[name] is not None and c[name]["interval"][1] <= most_
    # each half stands only if its neighbour loads its own resource and not much of the other
    apart = {"cache": c["hold"] is not None and small("hold_traffic", PLAN["hold_traffic_gb_s"]) and small("small_hold") and small("hold_refetch"), "traffic": c["move"] is not None and small("move_misses")}
    if not all(apart.values()) or c["cache"] is None or c["traffic"] is None:
        return "NOT SEPARATED: " + (" and ".join(n for n, ok in apart.items() if not ok) or "cache and traffic")
    enough = [n for n, k in (("CACHE SPACE", "cache"), ("TRAFFIC", "traffic")) if c[k]["interval"][0] >= most]
    if len(enough) == 2:
        return "EITHER IS ENOUGH"
    if enough:
        return enough[0]
    return "NEITHER ALONE" if max(c["cache"]["interval"][1], c["traffic"]["interval"][1]) <= least else "NOT TOLD APART"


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
            t.append(f"  {a:8} {v['cpu']:7.1f} ms of processor time, {pct(v['rise'])} over alone; {v['miss'] / 1e6:6.2f} million shared-cache misses, {v['traffic']:5.1f} GB/s in all, {v['beside']:5.1f} of it read by the neighbour, {v['probe']:5.1f} GB/s before it starts")
        lies = {k: " and ".join(str(x) for x in v) for k, v in c["between"].items()}
        t += [f"  of the decode's rise, with the leaks taken out: cache space {pct(c['cache'], '')}, traffic {pct(c['traffic'], '')}",
              f"  as measured: holding cache {pct(c['hold'], '')} at the decode's misses (between {lies['hold']}), moving memory {pct(c['move'], '')} at its traffic (between {lies['move']})",
              f"  leaks: 1 MiB held gives {pct(c['small_hold'], '')} of the rise; the holders fetch back {pct(c['hold_refetch'], '')} of the decode's added traffic; the movers give {pct(c['move_misses'], '')} of its added misses",
              f"  the whole machine's added traffic at the holders' match is {pct(c['hold_traffic_all'], '')} of the decode's, the measured decode's own included"]
    return "\n".join(t) + "\n"


def main(folder: Path) -> str:
    s = score([json.loads(x) for x in (folder / "rows.jsonl").read_text().splitlines()])
    (folder / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (folder / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
