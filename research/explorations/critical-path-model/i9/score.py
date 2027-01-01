#!/usr/bin/env python3
"""The frozen scoring of the critical-path run (../README.md, "What the run decides"): score.py RUN_FOLDER

Nothing here is fitted. Walls are medians over every call; intervals resample whole rounds (2,000 draws, fixed seed).
"""
import collections
import json
import random
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIMITS = {"bias_pct": 3.0, "mean_abs_pct": 5.0, "worst_pct": 12.0}
DRAWS = 2000
# ms: what a change must be predicted to move a call by before the run is asked to see it
FLOOR = 1.0


def resampled(by_round: dict, value) -> list[float]:
    rng, rounds = random.Random(20270101), sorted(by_round)
    got = sorted(value([by_round[rng.choice(rounds)] for _ in rounds]) for _ in range(DRAWS))
    return [got[int(0.025 * (DRAWS - 1))], got[int(0.975 * (DRAWS - 1))]]


def errors(pairs: list[tuple[float, float]]) -> dict:
    """Predicted against measured, in percent of measured: below zero is a prediction that was too fast"""
    e = [100 * (p / m - 1) for p, m in pairs]
    return {"cells": len(e), "bias_pct": statistics.mean(e), "mean_abs_pct": statistics.mean(map(abs, e)), "worst_pct": max(map(abs, e)), "too_fast": sum(x < 0 for x in e)}


def agreement(f: dict, got: list[float], threads: int) -> dict:
    """Whether a measured 95% interval `got` bears out the prediction `f`, by three tests that noise cannot pass.

    near: it meets the predicted interval, widened by `room`. seen: a change predicted to move the call by more than
    FLOOR does so, in that direction. not_shared: added work predicted to cost nothing costs less than its even share
    among the threads, which is what dividing processor time says."""
    low, high = f["interval_90"]
    added = f["added_ms"] or 0.0
    room = max(FLOOR, 0.25 * abs(f["delta_ms"]))
    room = min(room, max(FLOOR, 0.1 * added)) if added else room
    t = {"near": got[0] <= high + room and got[1] >= low - room}
    if low > FLOOR or high < -FLOOR:
        t["seen"] = got[0] > 0 if low > FLOOR else got[1] < 0
    elif added and high < FLOOR:
        t["not_shared"] = got[1] < added / threads
    return {"room_ms": room, "tests": t, "agrees": all(t.values())}


def score(rows: list[dict], frozen: dict) -> dict:
    flat = lambda rs: statistics.median(x for r in rs for x in r)  # noqa: E731
    walls = collections.defaultdict(dict)
    for r in rows:
        if r["part"] == "walls":
            walls[r["file"], r["contract"], r["threads"]][r["round"]] = r["ms"]
    cells = []
    for c in frozen["cells"]:
        by = walls[c["file"], c["contract"], c["threads"]]
        got = flat(by.values())
        cells.append({k: c.get(k) for k in ("file", "contract", "threads", "engine", "workers", "held_out", "wall_ms", "interval_90", "old_rule_ms", "edge_ms")} |
                     {"measured_ms": got, "measured_interval": resampled(by, flat), "error_pct": 100 * (c["wall_ms"] / got - 1),
                      "covered": c["interval_90"][0] <= got <= c["interval_90"][1]})
    # one worker's price is borrowed from another release's run, so the limits are for two and more (README.md)
    one, held = ([c for c in cells if c["held_out"] and (c["threads"] == 1) == k] for k in (True, False))
    ten = [c for c in held if c["threads"] == 10]
    new, new10, old10 = errors([(c["wall_ms"], c["measured_ms"]) for c in held]), errors([(c["wall_ms"], c["measured_ms"]) for c in ten]), errors([(c["old_rule_ms"], c["measured_ms"]) for c in ten])

    # cells that ask for different things and get one layout, averaged into one: how many separate tests there are
    same = collections.defaultdict(list)
    for c in held:
        same[c["file"], c["engine"], c["workers"]].append((c["wall_ms"], c["measured_ms"]))
    layouts = errors([tuple(map(statistics.mean, zip(*v, strict=True))) for v in same.values()])
    apart = {n: errors([(c["wall_ms"], c["measured_ms"]) for c in held if c["file"] in fs]) for n, fs in (("c00", ("c00",)), ("c03 and c04", ("c03", "c04")))}

    changes = []
    for f in frozen["interventions"]:
        by = {r["round"]: r for r in rows if r["part"] == "interventions" and all(r[k] == f[k] for k in ("id", "contract", "threads", "file"))}
        value = lambda rs: statistics.median(statistics.median(r["changed"]) - statistics.median(r["base"]) for r in rs)  # noqa: E731
        got, ci = value(by.values()), resampled(by, value)
        threads = next(c["os_threads"] for c in frozen["cells"] if all(c[k] == f[k] for k in ("contract", "threads", "file")))
        changes.append(f | {"measured_ms": got, "measured_interval": ci} | agreement(f, ci, threads))

    alone, copies = None, []
    for f in frozen["copies"]:
        by = collections.defaultdict(list)
        for r in rows:
            if r["part"] == "copies" and r["copies"] == f["copies"]:
                by[r["round"]] += [{k.removesuffix(":u"): float(v) for k, v in p["stat"].items() if v[:1].isdigit()} for p in r["processes"]]
        if not by:
            continue
        mean = lambda k: statistics.median(statistics.mean(x[k] for x in v) for v in by.values()) if all(k in x for v in by.values() for x in v) else None  # noqa: B023, E731
        now = {k: mean(k) for k in ("user_time", "cycles", "instructions")}
        alone = alone or now
        ratio = {k: v / alone[k] if v and alone[k] else None for k, v in now.items()}
        # cycles at equal instructions are stalls on the core; the rest of the time is its clock
        copies.append(f | {"measured_ratio": ratio["user_time"], "cycles_ratio": ratio["cycles"], "instructions_ratio": ratio["instructions"],
                           "covered": f["interval_90"][0] - 0.02 <= ratio["user_time"] <= f["interval_90"][1] + 0.02})

    account = []
    for c in frozen["cells"]:
        got = [x for r in rows if r["part"] == "account" and all(r[k] == c[k] for k in ("file", "contract", "threads")) for x in r["calls"]]
        if not got:
            continue
        role = lambda who, k: statistics.median(x["roles"].get(who, {}).get(k, 0.0) for x in got)  # noqa: B023, E731
        says = collections.Counter()
        for k, v in c["idle_ms"].items():
            says[{"consumer": "caller"}.get(k.split(":")[0], k.split(":")[0])] += v
        account.append({"contract": c["contract"], "threads": c["threads"], "file": c["file"], "head_ms": statistics.median(x["head"] for x in got), "tail_ms": statistics.median(x["tail"] for x in got),
                        "roles": {w: {"on_ms": role(w, "on"), "waiting_ms": role(w, "off"), "able_ms": role(w, "able"), "replayed_waiting_ms": says[w],
                                      "replayed_on_ms": sum(v for k, v in c["busy_ms"].items() if {"consumer": "caller", "consumer, decoding": "caller"}.get(k, k) == w)} for w in ("scanner", "worker", "caller")}})

    within = all(abs(new[k]) <= v for k, v in LIMITS.items())
    better = all(abs(new10[k]) < abs(old10[k]) for k in LIMITS)
    causal = all(c["agrees"] for c in changes)
    verdict = ("PASS" if within and better and causal else "PARTIAL" if better else "FAIL")
    return {"schema": 1, "release": frozen["release"], "verdict": verdict, "within_limits": within, "better_than_old_rule": better, "interventions_agree": causal, "limits": LIMITS,
            "held_out": new, "held_out_layouts": layouts, "held_out_apart": apart, "held_out_one": errors([(c["wall_ms"], c["measured_ms"]) for c in one]), "held_out_ten": new10, "old_rule_ten": old10, "development": errors([(c["wall_ms"], c["measured_ms"]) for c in cells if not c["held_out"]]),
            "coverage": {"covered": sum(c["covered"] for c in held), "of": len(held)}, "coverage_one": {"covered": sum(c["covered"] for c in one), "of": len(one)}, "cells": cells, "interventions": changes, "copies": copies, "account": account}


def report(s: dict) -> str:
    e = lambda x: f"bias {x['bias_pct']:+.1f}%, mean {x['mean_abs_pct']:.1f}%, worst {x['worst_pct']:.1f}%, too fast in {x['too_fast']} of {x['cells']}"  # noqa: E731
    t = [f"{s['release']}: {s['verdict']} (limits {s['within_limits']}, better than the old rule {s['better_than_old_rule']}, interventions {s['interventions_agree']})",
         f"held-out files, 2 to 20 workers: {e(s['held_out'])}; inside the 90% interval {s['coverage']['covered']} of {s['coverage']['of']}",
         f"the same, each layout once: {e(s['held_out_layouts'])}",
         *(f"the same, {k} alone: {e(v)}" for k, v in s["held_out_apart"].items()),
         f"held-out files, one worker (a borrowed price): {e(s['held_out_one'])}; inside {s['coverage_one']['covered']} of {s['coverage_one']['of']}",
         f"at ten workers: {e(s['held_out_ten'])}", f"the old rule there: {e(s['old_rule_ten'])}", f"x4 at other worker counts: {e(s['development'])}", ""]
    t += [f"{c['file']} {c['contract']:6} {c['threads']:2}  predicted {c['wall_ms']:7.1f} [{c['interval_90'][0]:.1f}, {c['interval_90'][1]:.1f}]  measured {c['measured_ms']:7.1f}  {c['error_pct']:+6.1f}%" for c in s["cells"]] + [""]
    t += [f"{c['id']:15} {c['contract']:6} {c['threads']:2} {c['file']}  added {c['added_ms'] or 0:5.1f}  predicted {c['delta_ms']:+6.1f}  measured {c['measured_ms']:+6.1f} [{c['measured_interval'][0]:+.1f}, {c['measured_interval'][1]:+.1f}]  {'agrees' if c['agrees'] else 'DISAGREES: not ' + ', '.join(k for k, v in c['tests'].items() if not v)}" for c in s["interventions"]] + [""]
    t += [f"{c['copies']:2} copies: user time x{c['measured_ratio']:.3f}, predicted x{c['user_ratio']:.3f} {c['interval_90']}; cycles x{c['cycles_ratio'] or float('nan'):.3f}" for c in s["copies"]] + [""]
    t += [f"{a['contract']:6} {a['threads']:2}  head {a['head_ms']:.1f} tail {a['tail_ms']:.1f}  " + "; ".join(f"{w} on {r['on_ms']:.0f} ({r['replayed_on_ms']:.0f}) waiting {r['waiting_ms']:.0f} ({r['replayed_waiting_ms']:.0f}) able {r['able_ms']:.1f}" for w, r in a["roles"].items()) for a in s["account"]]
    return "\n".join(t) + "\n"


def main(run: Path) -> tuple[str, str]:
    frozen = json.loads((HERE.parent / "frozen.json").read_text())
    s = score([json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()], frozen)
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    text = report(s)
    return text, text.splitlines()[0]


if __name__ == "__main__":
    print(main(Path(sys.argv[1]))[0])
