#!/usr/bin/env python3
"""The frozen scoring of the service-cost run (README.md, "What the run decides"): score.py RUN_FOLDER

Medians over every call; intervals resample whole rounds (2,000 draws, fixed seed)."""
import collections
import json
import math
import random
import statistics
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE)]
import transfer as T  # noqa: E402

PLAN, P = T.PLAN, T.P
DRAWS = 2000


def resampled(rounds: dict, value) -> list[float]:
    rng, names = random.Random(20270102), sorted(rounds)
    got = sorted(value([rounds[rng.choice(names)] for _ in names]) for _ in range(DRAWS))
    return [got[int(0.025 * (DRAWS - 1))], got[int(0.975 * (DRAWS - 1))]]


def errors(pairs) -> dict:
    e = [100 * (p / m - 1) for p, m in pairs]
    return {"cells": len(e), "bias_pct": statistics.mean(e), "mean_abs_pct": statistics.mean(map(abs, e)), "worst_pct": max(map(abs, e))}


def divided(rule_cpu: float, rule_wall: float, rounds: dict) -> dict:
    """How far the wall is from the published rule's, as two measured factors that multiply to the whole exactly:
    processor time over the rule's, and the rule's processors kept busy over those measured. `share` is the first's
    part of it, in logarithms. Neither is a cause (README.md)."""
    med = lambda rs, k: statistics.median(x for r in rs for x in r[k])  # noqa: E731
    logs = lambda rs: (math.log(med(rs, "cpu") / rule_cpu), math.log(med(rs, "ms") / rule_wall))  # noqa: E731
    cpu, wall = logs(rounds.values())
    share = resampled(rounds, lambda rs: (lambda c, t: c / t if abs(t) > 1e-9 else 0.0)(*logs(rs)))
    if abs(wall) < math.log(1.03):
        which = "within 3%"
    elif cpu * (wall - cpu) < 0 and min(abs(cpu), abs(wall - cpu)) > math.log(1.03):
        which = "opposed"  # the two pull apart, so neither has a share
    elif share[0] > 0.5:
        which = "more processor time" if wall > 0 else "less processor time"
    elif share[1] < 0.5:
        which = "fewer processors busy" if wall > 0 else "more processors busy"
    else:
        which = "undecided"
    return {"rule_cpu_ms": rule_cpu, "rule_wall_ms": rule_wall, "cpu_pct": 100 * (math.exp(cpu) - 1), "busy_pct": 100 * (math.exp(wall - cpu) - 1),
            "wall_pct": 100 * (math.exp(wall) - 1), "cpu_share": cpu / wall if abs(wall) > 1e-9 else None, "cpu_share_interval": share, "which": which}


def verify(rows: list[dict], blocks: dict, frozen: dict) -> None:
    """The predictions are what the known rows give, and were written after them and before every other"""
    known = [r for r in rows if r["part"] == "time" and r["file"] in PLAN["known"]]
    later = [r["t"] for r in rows if r not in known]
    if not max(r["t"] for r in known) < frozen["written_at_monotonic_ns"] < min(later):
        raise SystemExit("VOID: predictions.json was not written between the known files and the others")
    plain = lambda x: json.loads(json.dumps(x))  # noqa: E731
    if plain(predictions(known, blocks)["cells"]) != plain(frozen["cells"]):
        raise SystemExit("VOID: predictions.json is not what the known files give")


def stage_table(rows: list[dict], feats: dict) -> list[dict]:
    """Processor ns a unit by stage, file and cell, from the sampled clock scaled to the unsampled call's time"""
    by = collections.defaultdict(collections.Counter)
    core = collections.defaultdict(lambda: collections.defaultdict(float))
    for r in rows:
        if r["part"] == "stages" and r["pass"] == "clock":
            for stage, ms in r["stages"].items():
                by[r["file"], r["contract"], r["threads"]][stage] += ms
        elif r["part"] == "stages" and r["pass"] == "core":
            for event in ("cycles", "instructions"):
                for stage, count in r["events"].get(event, {}).items():
                    core[r["file"], r["contract"], r["threads"], stage][event] += count
    out = []
    for (file, contract, threads), c in sorted(by.items()):
        cpu, n = feats["cpu"][file, contract, threads], feats["counts"][file]
        total = sum(c.values())
        for stage, ms in sorted(c.items()):
            unit = T.table(contract, threads).get(stage, {}).get("unit", "out")
            out.append({"file": file, "contract": contract, "threads": threads, "stage": stage, "cpu_ms": ms / total * cpu, "unit": unit, "ns_per_unit": ms / total * cpu * 1e6 / n[unit],
                        "cycles_per_instruction": (lambda e: e["cycles"] / e["instructions"] if e.get("instructions") else None)(core.get((file, contract, threads, stage), {}))})
    return out


def predictions(rows: list[dict], blocks: dict) -> dict:
    """The held-out files' processor time, from the known files' alone"""
    got = collections.defaultdict(list)
    for r in rows:
        if r["part"] != "time" or r["file"] not in PLAN["known"]:
            raise ValueError("a held-out file was timed before its prediction")
        got[r["file"], r["contract"], r["threads"]] += r["cpu"]
    cells = {}
    for contract, threads in T.CELLS:
        feats = {f: T.features(contract, threads, blocks[f]) for f in blocks}
        points = [(feats[f], statistics.median(got[f, contract, threads])) for f in PLAN["known"]]
        k = {m: T.fit(points, m == "path") for m in ("path", "plain")}
        cells[f"{contract} {threads}"] = {"fit": k, **{m: {f: T.says(k[m], feats[f]) for f in (*PLAN["held_out"], *PLAN["apart"])} for m in k},
                                         "flat": dict.fromkeys((*PLAN["held_out"], *PLAN["apart"]), T.flat({f: y for f, (_, y) in zip(PLAN["known"], points, strict=True)}))}
    return {"schema": 1, "cells": cells}


def score(rows: list[dict], blocks: dict, predictions: dict) -> dict:
    timed, anchor = collections.defaultdict(dict), collections.defaultdict(dict)
    for r in rows:
        if r["part"] == "time":
            timed[r["file"], r["contract"], r["threads"]][r["round"]] = r
        elif r["part"] == "anchor":
            anchor[r["contract"], r["threads"]][r["round"]] = r
    med = lambda rs, k: statistics.median(x for r in rs for x in r[k])  # noqa: E731
    cpu = {k: med(v.values(), "cpu") for k, v in timed.items()}
    wall = {k: med(v.values(), "ms") for k, v in timed.items()}
    cells = []
    for contract, threads in T.CELLS:
        at = lambda f: (f, contract, threads)  # noqa: B023, E731
        feats = {f: T.features(contract, threads, blocks[f]) for f in blocks}
        known = {f: cpu[at(f)] for f in PLAN["known"]}
        out = {m: T.left_out(feats, known, m == "path") for m in ("path", "plain")}
        out["flat"] = {f: T.flat(known, f) for f in known}
        frozen = predictions["cells"][f"{contract} {threads}"]
        drift = med(anchor[contract, threads].values(), "cpu") / cpu[at("x4")] - 1
        row = {"contract": contract, "threads": threads, "fit": frozen["fit"], "anchor_drift_pct": 100 * drift, "files": {}}
        for f in (*PLAN["known"], *PLAN["held_out"], *PLAN["apart"]):
            p = {m: out[m][f] if f in known else frozen[m][f] for m in ("path", "plain", "flat")}
            row["files"][f] = {"cpu_ms": cpu[at(f)], "cpu_interval": resampled(timed[at(f)], lambda rs: med(rs, "cpu")), "wall_ms": wall[at(f)],
                               "predicted_ms": p["path"], "error_pct": 100 * (p["path"] / cpu[at(f)] - 1), "plain_error_pct": 100 * (p["plain"] / cpu[at(f)] - 1),
                               "flat_error_pct": 100 * (p["flat"] / cpu[at(f)] - 1)}
        for name, fs in (("left_out", PLAN["known"]), ("held_out", PLAN["held_out"])):
            row[name] = errors([(row["files"][f]["predicted_ms"], row["files"][f]["cpu_ms"]) for f in fs])
        row["held_out_flat"] = errors([(1 + row["files"][f]["flat_error_pct"] / 100, 1) for f in PLAN["held_out"]])
        within = {n: all(row[n][k] <= PLAN["limits"][k] for k in PLAN["limits"]) for n in ("left_out", "held_out")}
        steady = abs(100 * drift) <= PLAN["drift_pct"]
        allowed = 0 if steady else abs(100 * drift)  # a miss that the drift could not have made is still a miss
        missed = any(row["held_out"][k] > PLAN["limits"][k] + allowed for k in PLAN["limits"])
        row["outcome"] = "DOES NOT TRANSFER" if not within["left_out"] or missed else "TRANSFERS" if steady else "UNDECIDED"
        cells.append(row)

    owners = []
    for contract in PLAN["contracts"]:
        mode = P.CALIBRATION["modes"][contract]
        for f in (*PLAN["known"], *PLAN["held_out"]):
            rule = T.features(contract, 10, blocks[f])["priced_ms"]
            owners.append({"contract": contract, "file": f, "refused": sum(map(P.is_refused, blocks[f]))} | divided(rule, rule / mode["parallelism"], timed[f, contract, 10]))

    demand = json.loads((T.ROOT / "research/cost-map/demand/frozen.json").read_text())
    old = [{"mode": c["mode"], "file": c["file"], "measured_ms": wall[c["file"], c["mode"], 1 if c["mode"] == "one" else 10],
            **{k: c[k] for k in ("account_ms", "transfer_ms", "by_bytes_ms")}} for c in demand["cells"]]
    taken = {k: errors([(c[k], c["measured_ms"]) for c in old]) for k in ("account_ms", "transfer_ms", "by_bytes_ms")}
    better = all(abs(taken["transfer_ms"][k]) < abs(taken["account_ms"][k]) for k in ("bias_pct", "mean_abs_pct", "worst_pct"))

    named = {o: [f"{c['contract']} {c['threads']}" for c in cells if c["outcome"] == o and (c["contract"], c["threads"]) not in T.APART] for o in ("DOES NOT TRANSFER", "UNDECIDED")}
    verdict = next((o for o, c in named.items() if c), "TRANSFERS")
    counts = {f: {k: sum(b[k] for b in bs) for k in bs[0]} | {"bytes": sum(b["bits"] for b in bs) / 8} for f, bs in blocks.items()}
    return {"schema": 1, "release": PLAN["release"], "verdict": verdict, "failed": named["DOES NOT TRANSFER"], "undecided": named["UNDECIDED"],
            "limits": PLAN["limits"], "drift_pct": PLAN["drift_pct"], "cells": cells, "owners": owners,
            "demand": {"cells": old, "errors": taken, "transfer_follow_up": better}, "stages": stage_table(rows, {"cpu": cpu, "counts": counts})}


def report(s: dict) -> str:
    e = lambda x: f"bias {x['bias_pct']:+5.1f}% mean {x['mean_abs_pct']:4.1f}% worst {x['worst_pct']:4.1f}%"  # noqa: E731
    t = [f"{s['release']}: {s['verdict']}" + (f" ({', '.join(s['failed'] or s['undecided'])})" if s["failed"] or s["undecided"] else ""), ""]
    for c in s["cells"]:
        t.append(f"{c['contract']:6} {c['threads']:2}  a {c['fit']['path'][0]:.3f} b {c['fit']['path'][1]:6.2f} ms  left out: {e(c['left_out'])}  held out: {e(c['held_out'])}  (flat: {e(c['held_out_flat'])})  x4 drift {c['anchor_drift_pct']:+.1f}%  {c['outcome']}{'  (apart)' if (c['contract'], c['threads']) in T.APART else ''}")
        t.append("           " + "  ".join(f"{f} {v['error_pct']:+.1f} ({v['plain_error_pct']:+.1f})" for f, v in c["files"].items()))
    t += ["", "ten threads against the published rule: wall = processor time x processors kept busy (the rule's over the measured)"]
    t += [f"{o['contract']:6} {o['file']} refused {o['refused']:2}  wall {o['wall_pct']:+5.1f}%  processor time {o['cpu_pct']:+5.1f}%  busy {o['busy_pct']:+5.1f}%  {o['which']}" for o in s["owners"]]
    t += ["", "the price audit's frozen walls of c01 and c06 (research/cost-map/demand/RULE.md)"]
    t += [f"{k:12} {e(v)}" for k, v in s["demand"]["errors"].items()] + [f"transfer earns a follow-up: {s['demand']['transfer_follow_up']}", "", "processor ns a unit"]
    t += [f"{x['contract']:6} {x['threads']:2} {x['file']:5} {x['stage']:15} {x['cpu_ms']:7.1f} ms  {x['ns_per_unit']:.4f} per {x['unit']}" + (f"  {x['cycles_per_instruction']:.2f} cycles an instruction" if x["cycles_per_instruction"] else "") for x in s["stages"] if x["cpu_ms"] >= 0.5]
    return "\n".join(t) + "\n"


def main(run: Path) -> tuple[str, str]:
    read = lambda n: json.loads((run / n).read_text())  # noqa: E731
    rows, blocks, frozen = [json.loads(x) for x in (run / "rows.jsonl").read_text().splitlines()], read("blocks.json"), read("predictions.json")
    verify(rows, blocks, frozen)
    s = score(rows, blocks, frozen)
    (run / "score.json").write_text(json.dumps(s, indent=1) + "\n")
    text = report(s)
    return text, text.splitlines()[0]


if __name__ == "__main__":
    print(main(Path(sys.argv[1]))[0])
