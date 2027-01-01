#!/usr/bin/env python3
"""The frozen scoring of the wait-reasons run (README.md, "What the run decides"): score.py RUN_FOLDER

Thread time is added over the call's threads, each from the call's start to its end. Every interval resamples rounds."""
import collections
import json
import random
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "plan.json").read_text())
DRAWS = 2000
WORK = ("decode", "hash")
LIMITS = [f"limit: {x}, front block {y}" for x in ("window", "unread bytes") for y in ("unfinished", "unread")]


def account(call: dict) -> dict[str, float]:
    """ms of thread time by what it was: it adds to the call's wall times its threads"""
    got: collections.Counter = collections.Counter()
    for t in call["threads"]:
        for kind, (_, wall, cpu) in t["spans"].items():
            if kind in WORK:
                got["work"] += cpu
                got["work, off the processor"] += wall - cpu
            else:
                got[kind] += wall
        for k in ("start", "end", "between"):
            got[("caller: " if t["caller"] else "worker: ") + k] += t[k]
    return dict(got)


def whole(call: dict, workers: int, blocks: int) -> None:
    """Every thread is there, each one's time is its call's with nothing counted twice, and every block was decoded in the pool"""
    threads = call["threads"]
    if len(threads) != workers + 1 or sum(t["caller"] for t in threads) != 1:
        raise SystemExit(f"VOID: {len(threads)} threads recorded, not {workers} workers and a caller")
    for t in threads:
        parts = [t["start"], t["end"], t["between"], *(wall for _, wall, _ in t["spans"].values())]
        if min(parts) < -0.001 or abs(sum(parts) - call["ms"]) > 0.001 * call["ms"]:
            raise SystemExit(f"VOID: a thread's time is {parts} of {call['ms']:.3f} ms")
    if (got := sum(t["spans"].get("decode", [0])[0] for t in threads)) != blocks:
        raise SystemExit(f"VOID: {got} blocks decoded in the pool, not {blocks}")


def reasons(parts: dict[str, float]) -> dict[str, float]:
    """the account's idle parts by plan.json's reasons: a part that no reason claims is an error"""
    got = dict.fromkeys(PLAN["reasons"], 0.0)
    for part, ms in parts.items():
        if part != "work":
            (name,) = [n for n, starts in PLAN["reasons"].items() if any(part.startswith(x) for x in starts)]
            got[name] += ms
    return got


def interval(rounds: list[int], value) -> list[float]:
    rng = random.Random(20270103)
    s = sorted(value([rng.choice(rounds) for _ in rounds]) for _ in range(DRAWS))
    return [s[int(0.025 * (DRAWS - 1))], s[int(0.975 * (DRAWS - 1))]]


def verdict_of(cell: dict) -> str:
    """README.md, "What the run decides", in its order"""
    cost = [v["recording_costs_interval"] for v in cell["recording"].values()]
    limit = {b: 0.02 * w for b, w in cell["wall_ms"].items()}
    if any(lo > limit[b] or hi < -limit[b] for b, (lo, hi) in zip(cell["recording"], cost, strict=True)):
        return "VOID: the recording moved a wall by more than 2%"
    loose = "" if all(-limit[b] <= lo and hi <= limit[b] for b, (lo, hi) in zip(cell["recording"], cost, strict=True)) else " (the recording's cost is not shown to be within 2%)"
    if cell["idle_grew_interval"][0] <= 0:
        return "NOT REPRODUCED: the candidate's threads do not idle more" + loose
    if not cell["named"]:
        return "NO SINGLE WAIT" + loose
    if cell["named"] not in PLAN["removes"]:
        return f"NAMED, with no lever here to test it: {cell['named']}" + loose
    return f"NAMED, {'and its lever gives the time back' if cell['lever_gives_it_back'] else 'but its lever does not give the time back'}: {cell['named']}" + loose


def score(rows: list[dict]) -> dict:
    walls: dict = collections.defaultdict(dict)
    accounts: dict = collections.defaultdict(dict)
    for r in rows:
        k = (r["build"], r["lever"], r["file"], r["sink"])
        recorded = PLAN["levers"][r["lever"]]["env"].get("WAITS_RECORD") != "0"
        if r["round"] in walls[k] or len(r["calls"]) != PLAN["calls"]:
            raise SystemExit(f"VOID: {k} round {r['round']} is there twice or lacks a call")
        walls[k][r["round"]] = statistics.mean(c["ms"] for c in r["calls"])
        if recorded:
            for c in r["calls"]:
                whole(c, PLAN["levers"][r["lever"]]["workers"], PLAN["files"][r["file"]]["blocks"])
            parts = [account(c) for c in r["calls"]]
            accounts[k][r["round"]] = {x: statistics.mean(p.get(x, 0.0) for p in parts) for x in set().union(*parts)}
    rounds = sorted({r["round"] for r in rows})
    due = len(PLAN["builds"]) * len(PLAN["levers"]) * len(PLAN["files"]) * len(PLAN["sinks"])
    if len(walls) != due or any(sorted(w) != rounds for w in walls.values()):
        raise SystemExit("VOID: a round lacks a cell")
    return judged([cell(walls, accounts, rounds, file, sink) for file in PLAN["files"] for sink in PLAN["sinks"]])


def judged(cells: list[dict]) -> dict:
    first = next(c for c in cells if (c["file"], c["sink"]) == ("x4", "hash"))
    return {"schema": 1, "verdict": verdict_of(first), "cells": cells}


def cell(walls: dict, accounts: dict, rounds: list[int], file: str, sink: str) -> dict:
    def wall(build, lever, rs):
        return statistics.mean(walls[build, lever, file, sink][i] for i in rs)

    def part(build, name, rs, lever="as shipped"):
        return statistics.mean(accounts[build, lever, file, sink][i].get(name, 0.0) for i in rs)

    by_round = {b: {i: reasons(accounts[b, "as shipped", file, sink][i]) for i in rounds} for b in PLAN["builds"]}

    def grew(name, rs):
        return statistics.mean(by_round["candidate"][i][name] - by_round["stock"][i][name] for i in rs)

    def idle(rs):
        return sum(grew(x, rs) for x in PLAN["reasons"])

    def share(name, rs):
        """of the growth of the reasons that grew, so that one that fell cannot lift another past the whole"""
        up = sum(max(grew(x, rs), 0.0) for x in PLAN["reasons"])
        return max(grew(name, rs), 0.0) / up if up > 0 else 0.0

    def gains(build, lever, rs):
        return wall(build, "as shipped", rs) - wall(build, lever, rs)

    by = {x: {"stock_ms": statistics.mean(by_round["stock"][i][x] for i in rounds), "candidate_ms": statistics.mean(by_round["candidate"][i][x] for i in rounds),
              "grew_ms": grew(x, rounds), "share": share(x, rounds), "share_interval": interval(rounds, lambda rs: share(x, rs))} for x in PLAN["reasons"]}  # noqa: B023
    named = next((x for x, v in by.items() if v["share_interval"][0] > 0.5 and interval(rounds, idle)[0] > 0), None)  # (shares add to one: two cannot both pass)
    # the time the wait added, as wall: capped at all of the added idle time, which is all there is to give back
    owed = min(by[named]["grew_ms"], idle(rounds)) / (PLAN["levers"]["as shipped"]["workers"] + 1) if named else None
    levers = {x: {"wall_ms": {b: wall(b, x, rounds) for b in PLAN["builds"]}, "gains_ms": {b: gains(b, x, rounds) for b in PLAN["builds"]},
                  "gains_interval": {b: interval(rounds, lambda rs: gains(b, x, rs)) for b in PLAN["builds"]},  # noqa: B023
                  "candidate_more_ms": gains("candidate", x, rounds) - gains("stock", x, rounds),
                  "candidate_more_interval": interval(rounds, lambda rs: gains("candidate", x, rs) - gains("stock", x, rs))} for x in PLAN["levers"]}  # noqa: B023
    parts = sorted({x for b in PLAN["builds"] for i in rounds for x in accounts[b, "as shipped", file, sink][i]})
    left = {x: {b: sum(part(b, p, rounds, x) for p in LIMITS) if x != "unrecorded" else None for b in PLAN["builds"]} for x in PLAN["levers"]}
    return {"file": file, "sink": sink, "wall_ms": {b: wall(b, "as shipped", rounds) for b in PLAN["builds"]}, "work_ms": {b: part(b, "work", rounds) for b in PLAN["builds"]},
            "idle_grew_ms": idle(rounds), "idle_grew_interval": interval(rounds, idle), "reasons": by, "parts_ms": {x: {b: part(b, x, rounds) for b in PLAN["builds"]} for x in parts},
            "named": named, "owed_ms": owed, "lever_gives_it_back": bool(named) and any(levers[x]["candidate_more_interval"][0] >= owed / 2 for x in PLAN["removes"].get(named, [])),
            "levers": levers, "limit_waits_left_ms": left,
            "recording": {b: {"recording_costs_ms": gains(b, "unrecorded", rounds), "recording_costs_interval": levers["unrecorded"]["gains_interval"][b]} for b in PLAN["builds"]}}


def report(s: dict) -> str:
    def span(x):
        return f"[{x[0]:+.1f}, {x[1]:+.1f}]"

    t = [s["verdict"]]
    for c in s["cells"]:
        t += ["", f"{c['file']} {c['sink']}: wall {c['wall_ms']['stock']:.1f} -> {c['wall_ms']['candidate']:.1f} ms, work {c['work_ms']['stock']:.0f} -> {c['work_ms']['candidate']:.0f}, "
                  f"idle grew {c['idle_grew_ms']:+.0f} {span(c['idle_grew_interval'])} ms of thread time; named: {c['named']}"]
        t += [f"  {k:38} {v['stock_ms']:7.1f} -> {v['candidate_ms']:7.1f}  {100 * v['share']:3.0f}% of what grew [{100 * v['share_interval'][0]:.0f}, {100 * v['share_interval'][1]:.0f}]" for k, v in c["reasons"].items()]
        t += ["  in parts:"] + [f"    {k:44} {v['stock']:7.1f} -> {v['candidate']:7.1f}" for k, v in c["parts_ms"].items()]
        t += ["  levers, ms of wall gained by 0.5.42, by the candidate, and the candidate's gain over 0.5.42's (waits on the limits that are left):"]
        t += [f"    {k:16} {v['gains_ms']['stock']:+6.1f} {span(v['gains_interval']['stock'])}  {v['gains_ms']['candidate']:+6.1f} {span(v['gains_interval']['candidate'])}  {v['candidate_more_ms']:+6.1f} {span(v['candidate_more_interval'])}"
              + ("" if k == "unrecorded" else f"  ({c['limit_waits_left_ms'][k]['stock']:.0f}, {c['limit_waits_left_ms'][k]['candidate']:.0f})") for k, v in c["levers"].items() if k != "as shipped"]
    return "\n".join(t) + "\n"


def main(run: Path) -> str:
    s = score([json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()])
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (run / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
    print((Path(sys.argv[1]) / "report.txt").read_text())
