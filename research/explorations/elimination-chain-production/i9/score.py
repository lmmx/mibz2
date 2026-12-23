"""The frozen rule of bench-elimination-chain-i9 (README.md beside this file), applied to one
attempt's directory: per cell, cand/base paired median wall over complete rounds, peak RSS,
output agreement; ld_blocks.store_forward at 1T from perf stat; then the verdict, printed as
the last line.

    python3 score.py RUN_DIR [--smoke]
"""

from __future__ import annotations

import json
import statistics
import sys
from pathlib import Path

FLAVOURS = ("default", "jcc32")
# (corpus, threads, rounds): the decision cell first, then the guards
CELLS = (("wikidata", 1, 16), ("wikidata", 6, 16), ("wikidata", 10, 16), ("text", 1, 12), ("text", 10, 12))
CONFIRM, STOP, GUARD = 0.980, 0.985, 1.005
# peak RSS: a cell's cand median may exceed base's by no more than this: page granularity at
# one thread; at more, the blocks in flight move peak RSS run to run (114-135 MB at text/10T
# in one VM smoke), so a median wanders by a few percent with no change in what is allocated
RSS_SLACK_1T, RSS_SLACK_MT = 0.01, 0.05
STORE_FORWARD = "ld_blocks.store_forward"


class Void(Exception):
    pass


def arm_of(rec: dict) -> str:
    arm = rec["arm"]
    if arm == "mibz2":
        return "cand"
    if arm.startswith("mibz2@"):
        return "base"
    raise Void(f"unexpected arm {arm!r}")


def cell(path: Path, rounds: int, threads: int) -> dict:
    """One cell's paired figures, or Void if it is incomplete or its outputs disagree"""
    if not path.is_file():
        raise Void(f"{path.name} is missing")
    by_round: dict[int, dict[str, dict]] = {}
    hashes = set()
    for line in path.read_text().splitlines():
        if not line.strip():
            continue
        rec = json.loads(line)
        if rec.get("termination") != "success" or rec.get("err"):
            raise Void(f"{path.name}: round {rec.get('round')} {rec.get('arm')} did not decode: {rec.get('err')!r}")
        arm = arm_of(rec)
        r = by_round.setdefault(rec["round"], {})
        if arm in r:
            raise Void(f"{path.name}: round {rec['round']} has two {arm} runs")
        r[arm] = rec
        hashes.add((rec["hash"], rec["out"]))
    complete = sorted(k for k, v in by_round.items() if set(v) == {"base", "cand"})
    if len(complete) != rounds or len(by_round) != rounds:
        raise Void(f"{path.name}: {len(complete)} complete rounds of {len(by_round)}, {rounds} required")
    if len(hashes) != 1:
        raise Void(f"{path.name}: the arms' outputs differ: {sorted(hashes)}")
    ratios = [by_round[k]["cand"]["wall"] / by_round[k]["base"]["wall"] for k in complete]
    cpu = [by_round[k]["cand"]["cpu"] / by_round[k]["base"]["cpu"] for k in complete]
    rss = {a: statistics.median(by_round[k][a]["rss_kb"] for k in complete) for a in ("base", "cand")}
    return {
        "rounds": len(complete),
        "wall_ratio": statistics.median(ratios),
        "wall_ratio_min": min(ratios),
        "wall_ratio_max": max(ratios),
        "cpu_ratio": statistics.median(cpu),
        "base_wall": statistics.median(by_round[k]["base"]["wall"] for k in complete),
        "cand_wall": statistics.median(by_round[k]["cand"]["wall"] for k in complete),
        "rss_kb": rss,
        "rss_ok": rss["cand"] <= rss["base"] * (1 + (RSS_SLACK_1T if threads == 1 else RSS_SLACK_MT)),
    }


def perf_counts(path: Path) -> dict[str, float]:
    """`perf stat -x,` output: value, unit, event, ...; uncounted events left out"""
    out = {}
    for line in path.read_text().splitlines():
        f = line.split(",")
        if line.startswith("#") or len(f) < 3:
            continue
        try:
            out[f[2]] = float(f[0])
        except ValueError:
            pass
    return out


def counters(run: Path) -> dict:
    """Per flavour and arm, each event's median over repetitions"""
    res: dict = {}
    pdir = run / "perf"
    if not pdir.is_dir():
        return res
    for f in FLAVOURS:
        for arm in ("base", "cand"):
            reps = [perf_counts(p) for p in sorted(pdir.glob(f"{f}-{arm}-*.csv"))]
            events = set().union(*reps) if reps else set()
            res.setdefault(f, {})[arm] = {
                e: statistics.median(r[e] for r in reps) for e in sorted(events) if all(e in r for r in reps)
            }
    return res


def verdict(cells: dict, ctr: dict) -> str:
    r1 = {f: cells[f]["wikidata-1t"]["wall_ratio"] for f in FLAVOURS}
    sf = {}
    for f in FLAVOURS:
        b, c = ctr.get(f, {}).get("base", {}), ctr.get(f, {}).get("cand", {})
        if STORE_FORWARD in b and STORE_FORWARD in c and b[STORE_FORWARD] > 0:
            sf[f] = c[STORE_FORWARD] / b[STORE_FORWARD]
    head = "; ".join(f"wikidata/1T {f} {r1[f]:.4f}" for f in FLAVOURS)
    sfs = ", ".join(f"{f} {v:.3f}" for f, v in sf.items()) or "not measured"
    if any(v > STOP for v in r1.values()):
        return f"STOP: {head} (stop above {STOP}); store_forward cand/base {sfs}"
    if any(v >= 1.0 for v in sf.values()):
        return f"STOP: ld_blocks.store_forward did not fall ({sfs}); {head}"
    if not all(v <= CONFIRM for v in r1.values()):
        return f"INCONCLUSIVE: {head} (between {CONFIRM} and {STOP}; recorded, not rerun)"
    failed = [
        f"{f} {k} {c['wall_ratio']:.4f}"
        for f in FLAVOURS
        for k, c in cells[f].items()
        if k != "wikidata-1t" and c["wall_ratio"] > GUARD
    ] + [
        f"{f} {k} peak RSS {c['rss_kb']['cand']:.0f} KB > {c['rss_kb']['base']:.0f} KB"
        for f in FLAVOURS
        for k, c in cells[f].items()
        if not c["rss_ok"]
    ]
    if failed:
        return f"GUARD FAILED: {head}; " + "; ".join(failed)
    return f"CONFIRMED: {head}; every guard at most {GUARD}; no peak-RSS increase; store_forward cand/base {sfs}"


def score(run: Path, smoke: bool = False) -> tuple[dict, str]:
    report: dict = {"cells": {}, "counters": {}}
    try:
        ex = [json.loads(l) for l in (run / "exactness.jsonl").read_text().splitlines() if l.strip()]
        if len(ex) != 2 * len(FLAVOURS) * 2 * 2 or not all(e["ok"] for e in ex):
            raise Void(f"exactness: {sum(e['ok'] for e in ex)} of {len(ex)} decodes exact, 16 required")
        for f in FLAVOURS:
            for corpus, t, rounds in CELLS:
                report["cells"].setdefault(f, {})[f"{corpus}-{t}t"] = cell(
                    run / f"runs-{f}-{corpus}-{t}t.jsonl", 2 if smoke else rounds, t
                )
        report["counters"] = counters(run)
        line = verdict(report["cells"], report["counters"])
    except Void as e:
        line = f"VOID: {e}"
    if smoke:
        line = "SMOKE (not evidence): " + line
    return report, line


def main(argv: list[str]) -> int:
    run = Path(argv[1])
    report, line = score(run, "--smoke" in argv[2:])
    for f, cs in report["cells"].items():
        for k, c in cs.items():
            print(
                f"{f:8} {k:12} wall cand/base {c['wall_ratio']:.4f} [{c['wall_ratio_min']:.3f}, "
                f"{c['wall_ratio_max']:.3f}] cpu {c['cpu_ratio']:.4f} base {c['base_wall']:.4f}s "
                f"rss {c['rss_kb']['base']:.0f}/{c['rss_kb']['cand']:.0f} KB"
            )
    for f, arms in report["counters"].items():
        for arm, ev in arms.items():
            print(f"{f:8} perf {arm}: " + ", ".join(f"{e} {v:.4g}" for e, v in ev.items()))
    (run / "score.json").write_text(json.dumps({**report, "verdict": line}, indent=1) + "\n")
    print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
