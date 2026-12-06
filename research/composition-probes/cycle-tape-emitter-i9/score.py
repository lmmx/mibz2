"""Frozen scorer for bench-cycle-tape-emitter-i9 (README.md, "Decision rule").

    python3 score.py [--plan PLAN] [--rule transfer|guard|crossover] BATCH_JSON...   the final bundle's batch-NNNN.json records,
                                                   in order (PLAN: bench-cycle-tape-emitter-i9.json,
                                                   or a variant registered with the same arms)

verify_grid (bench/coop_measure.py) must accept the complete grid before anything is scored.
Prints one JSON object: per-thread A/A, control and candidate intervals, RSS and CPU ratios,
and the frozen verdicts. Ratios are candidate / baseline: below 1 is faster.
"""

import json
import math
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import coop_measure  # noqa: E402

PLAN = ROOT / "bench/cooperative/bench-cycle-tape-emitter-i9.json"
A, B = "cells-workers-shipped-a", "cells-workers-shipped-b"
COPY = "cells-workers-coupled4-copy"
CANDIDATES = ("cells-workers-chunk8-split16", "cells-workers-cycletape-packed16")
AA_BAND = (0.97, 1.03)
RSS_LIMIT = 1.05
# Student's t, 97.5% quantile, df 1-30 (bench/coop_decoder.py)
T975 = [12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179,
        2.160, 2.145, 2.131, 2.120, 2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064,
        2.060, 2.056, 2.052, 2.048, 2.045, 2.042]  # fmt: skip


def geo_ci(ratios):
    logs = [math.log(r) for r in ratios]
    m = statistics.fmean(logs)
    h = T975[min(len(logs) - 1, len(T975)) - 1] * statistics.stdev(logs) / math.sqrt(len(logs))
    return [round(math.exp(m), 4), round(math.exp(m - h), 4), round(math.exp(m + h), 4)]


def cell_class(ci):
    if ci[2] < 1.0:
        return "WIN"
    if ci[1] > 1.0:
        return "HARM"
    return "NEUTRAL"


def verdict(classes, rss8):
    """The frozen per-candidate verdict from its per-thread classes and its 8-thread RSS ratio."""
    if classes[1] == "HARM":
        return "REGRESSES"
    high = [t for t in (8, 10, 20) if classes[t] == "HARM"]
    if high and any(classes[t] == "WIN" for t in (1, 4)):
        return f"L3-CROSSOVER at {min(high)} threads"
    if (
        classes[1] == "WIN"
        and (classes[8] == "WIN" or classes[10] == "WIN")
        and not any(c == "HARM" for c in classes.values())
        and rss8 <= RSS_LIMIT
    ):
        return "TRANSFERS"
    return "INCONCLUSIVE"


def guard_verdict(classes, walls):
    """Frozen guard rule (README, variant (e)): GUARD-HARM at the fewest threads whose interval
    lies wholly above 1; otherwise GUARD-PASS, naming any point estimate above 1.05 as a cost."""
    harm = [t for t in sorted(classes) if classes[t] == "HARM"]
    if harm:
        return f"GUARD-HARM at {harm[0]} threads"
    costly = [t for t in sorted(walls) if walls[t] > 1.05]
    return "GUARD-PASS" + (f" (point cost above 5% at {costly})" if costly else "")


def crossover_verdict(classes):
    """Frozen crossover rule (README, variant (b)): the largest thread count still WIN, the
    fewest HARM, and whether HARM persists at every count above that fewest."""
    ts = sorted(classes)
    win = [t for t in ts if classes[t] == "WIN"]
    harm = [t for t in ts if classes[t] == "HARM"]
    if not harm:
        return f"NO-HARM (last WIN {win[-1] if win else None})"
    first = harm[0]
    persists = all(classes[t] == "HARM" for t in ts if t >= first)
    return f"HARM from {first} threads ({'persistent' if persists else 'intermittent'}; last WIN {win[-1] if win else None})"


def score(plan, records, rule="transfer"):
    samples = coop_measure.verify_grid(plan, records)
    cell = {}
    for s in samples:
        cell[(s["round"], s["threads"], s["arm"])] = s
    rounds = sorted({s["round"] for s in samples})
    threads = plan["measure"]["threads"]
    out = {"rounds": len(rounds), "hash": samples[0]["hash"], "threads": {}}
    valid = True
    for t in threads:
        base = {r: math.sqrt(cell[(r, t, A)]["wall"] * cell[(r, t, B)]["wall"]) for r in rounds}
        base_cpu = {r: math.sqrt(cell[(r, t, A)]["cpu"] * cell[(r, t, B)]["cpu"]) for r in rounds}
        base_rss = {r: math.sqrt(cell[(r, t, A)]["rss_kb"] * cell[(r, t, B)]["rss_kb"]) for r in rounds}
        aa = geo_ci([cell[(r, t, B)]["wall"] / cell[(r, t, A)]["wall"] for r in rounds])
        aa_ok = AA_BAND[0] <= aa[0] <= AA_BAND[1]
        valid &= aa_ok
        row = {
            "median_wall_ms": {
                arm: round(1000 * statistics.median(cell[(r, t, arm)]["wall"] for r in rounds), 2)
                for arm in plan["measure"]["arms"]
            },
            "aa_b_over_a": aa,
            "aa_in_band": aa_ok,
        }
        for arm in (COPY,) + CANDIDATES:
            row[arm] = {
                "wall": geo_ci([cell[(r, t, arm)]["wall"] / base[r] for r in rounds]),
                "cpu": geo_ci([cell[(r, t, arm)]["cpu"] / base_cpu[r] for r in rounds]),
                "rss": geo_ci([cell[(r, t, arm)]["rss_kb"] / base_rss[r] for r in rounds]),
                "wins": sum(cell[(r, t, arm)]["wall"] < base[r] for r in rounds),
            }
            row[arm]["class"] = cell_class(row[arm]["wall"])
        copy = row[COPY]["wall"][0]
        row["copy_in_band"] = AA_BAND[0] <= copy <= AA_BAND[1]
        out["threads"][t] = row
    out["aa_valid"] = valid
    out["verdicts"] = {}
    for arm in CANDIDATES:
        if not valid:
            out["verdicts"][arm] = "VOID (A/A outside band)"
            continue
        classes = {t: out["threads"][t][arm]["class"] for t in threads}
        if rule == "guard":
            walls = {t: out["threads"][t][arm]["wall"][0] for t in threads}
            out["verdicts"][arm] = guard_verdict(classes, walls)
        elif rule == "crossover":
            out["verdicts"][arm] = crossover_verdict(classes)
        else:
            out["verdicts"][arm] = verdict(classes, out["threads"][8][arm]["rss"][0])
    return out


def main(argv):
    plan_path, rule = PLAN, "transfer"
    while argv[:1] in (["--plan"], ["--rule"]):
        if argv[0] == "--plan":
            plan_path = Path(argv[1])
        else:
            rule = argv[1]
        argv = argv[2:]
    plan = json.loads(plan_path.read_text())
    records = [json.loads(Path(p).read_text()) for p in argv]
    print(json.dumps(score(plan, records, rule), indent=1, sort_keys=True))


if __name__ == "__main__":
    main(sys.argv[1:])
