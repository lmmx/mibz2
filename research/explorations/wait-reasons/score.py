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


def whole(call: dict) -> None:
    """every thread's spans and the time between them add to the call"""
    for t in call["threads"]:
        total = t["start"] + t["end"] + t["between"] + sum(wall for _, wall, _ in t["spans"].values())
        if abs(total - call["ms"]) > 0.001 * call["ms"]:
            raise SystemExit(f"VOID: a thread's time adds to {total:.3f} of {call['ms']:.3f} ms")


def interval(rounds: list[int], value) -> list[float]:
    rng = random.Random(20270103)
    s = sorted(value([rng.choice(rounds) for _ in rounds]) for _ in range(DRAWS))
    return [s[int(0.025 * (DRAWS - 1))], s[int(0.975 * (DRAWS - 1))]]


def score(rows: list[dict]) -> dict:
    walls, accounts = collections.defaultdict(dict), collections.defaultdict(dict)
    for r in rows:
        k = (r["build"], r["lever"], r["file"], r["sink"])
        walls[k][r["round"]] = statistics.mean(c["ms"] for c in r["calls"])
        for c in r["calls"]:
            whole(c)
        parts = [account(c) for c in r["calls"] if c["threads"]]
        if parts:
            accounts[k][r["round"]] = {x: statistics.mean(p.get(x, 0.0) for p in parts) for x in set().union(*parts)}
    rounds = sorted({r["round"] for r in rows})
    due = len(PLAN["builds"]) * len(PLAN["levers"]) * len(PLAN["files"]) * len(PLAN["sinks"])
    if len(walls) != due or any(sorted(w) != rounds for w in walls.values()):
        raise SystemExit("VOID: a round lacks a cell")
    mean = lambda d, rs, x=None: statistics.mean(d[i] if x is None else d[i].get(x, 0.0) for i in rs)  # noqa: E731
    cells = []
    for file in PLAN["files"]:
        for sink in PLAN["sinks"]:
            at = lambda build, lever: (build, lever, file, sink)  # noqa: B023, E731
            stock, cand = accounts[at("stock", "as shipped")], accounts[at("candidate", "as shipped")]
            kinds = sorted(set().union(*stock.values(), *cand.values()) - {"work"})
            grew = lambda rs, x: mean(cand, rs, x) - mean(stock, rs, x)  # noqa: B023, E731
            idle = lambda rs: sum(grew(rs, x) for x in kinds)  # noqa: B023, E731
            total = idle(rounds)
            by = {}
            for x in kinds:
                share = interval(rounds, lambda rs: grew(rs, x) / idle(rs) if idle(rs) > 0 else 0.0)  # noqa: B023
                by[x] = {"stock_ms": mean(stock, rounds, x), "candidate_ms": mean(cand, rounds, x), "grew_ms": grew(rounds, x),
                         "share": grew(rounds, x) / total if total > 0 else 0.0, "share_interval": share}
            base, threads = walls[at("candidate", "as shipped")], PLAN["levers"]["as shipped"]["workers"] + 1
            levers = {}
            for build in PLAN["builds"]:
                for lever in PLAN["levers"]:
                    d, b = walls[at(build, lever)], walls[at(build, "as shipped")]
                    levers[f"{build}: {lever}"] = {"wall_ms": mean(d, rounds), "gains_ms": mean(b, rounds) - mean(d, rounds), "gains_interval": interval(rounds, lambda rs: mean(b, rs) - mean(d, rs))}  # noqa: B023
            steady = all(abs(levers[f"{b}: unrecorded"]["gains_ms"]) <= 0.02 * levers[f"{b}: as shipped"]["wall_ms"] for b in PLAN["builds"])
            named = next((x for x, v in by.items() if v["share_interval"][0] > 0.5), None) if total > 0 else None
            owed = by[named]["grew_ms"] / threads if named else None
            gives = bool(named) and any(levers[f"candidate: {x}"]["gains_interval"][0] >= owed / 2 for x in PLAN["removes"].get(named, []))
            cells.append({"file": file, "sink": sink, "wall_ms": {"stock": mean(walls[at("stock", "as shipped")], rounds), "candidate": mean(base, rounds)},
                          "work_ms": {"stock": mean(stock, rounds, "work"), "candidate": mean(cand, rounds, "work")}, "idle_grew_ms": total, "idle_grew_interval": interval(rounds, idle),
                          "reasons": by, "named": named, "owed_ms": owed, "lever_gives_it_back": gives, "levers": levers, "recording_within_2pct": steady})
    first = next(c for c in cells if (c["file"], c["sink"]) == ("x4", "hash"))
    if not first["recording_within_2pct"]:
        verdict = "VOID: the recording moved the wall by more than 2%"
    elif first["idle_grew_interval"][0] <= 0:
        verdict = "NOT REPRODUCED: the candidate's threads do not idle more"
    elif not first["named"]:
        verdict = "NO SINGLE WAIT"
    else:
        verdict = f"NAMED, {'and its lever gives the time back' if first['lever_gives_it_back'] else 'but no lever gives the time back'}: {first['named']}"
    return {"schema": 1, "verdict": verdict, "cells": cells}


def report(s: dict) -> str:
    t = [s["verdict"]]
    for c in s["cells"]:
        t += ["", f"{c['file']} {c['sink']}: wall {c['wall_ms']['stock']:.1f} -> {c['wall_ms']['candidate']:.1f} ms, work {c['work_ms']['stock']:.0f} -> {c['work_ms']['candidate']:.0f}, "
                  f"the rest grew {c['idle_grew_ms']:.0f} [{c['idle_grew_interval'][0]:.0f}, {c['idle_grew_interval'][1]:.0f}] ms of thread time; named: {c['named']}"]
        t += [f"  {k:26} {v['stock_ms']:7.1f} -> {v['candidate_ms']:7.1f}  share {100 * v['share']:4.0f}% [{100 * v['share_interval'][0]:.0f}, {100 * v['share_interval'][1]:.0f}]" for k, v in sorted(c["reasons"].items(), key=lambda x: -abs(x[1]["grew_ms"]))]
        t += [f"  {k:26} {v['wall_ms']:7.1f} ms, gains {v['gains_ms']:+.1f} [{v['gains_interval'][0]:+.1f}, {v['gains_interval'][1]:+.1f}]" for k, v in c["levers"].items()]
    return "\n".join(t) + "\n"


def main(run: Path) -> str:
    s = score([json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()])
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    (run / "report.txt").write_text(report(s))
    return s["verdict"]


if __name__ == "__main__":
    print(main(Path(sys.argv[1])))
    print((Path(sys.argv[1]) / "report.txt").read_text())
