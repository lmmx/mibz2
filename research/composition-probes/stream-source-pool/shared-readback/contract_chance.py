#!/usr/bin/env python3
"""How often does the release-scaling contract refuse a build that changes nothing?

    python3 contract_chance.py CONTRACT_DIR [--draws 1500] [--rounds 12] [--seed 1] [--normal]
                               [--keep-wikidata-from THREADS]

CONTRACT_DIR holds a finished contract's runs.jsonl. Each draw keeps that run's base rows and gives
every cell a candidate with no effect: the base's wall time multiplied by a paired log-ratio
residual of the same cell, its mean removed, drawn with replacement (--normal: from a normal of the
same spread). CPU time and memory equal the base's, so only wall time can refuse. The repository's
own judge then decides. --keep-wikidata-from N
gives Wikidata its measured change from N threads up, so the draw is a build with those gains and
no effect elsewhere. Cells are drawn independently, so a disturbance shared between cells is not
modelled. Centred residuals are slightly narrow, so they are widened by sqrt(n / (n - 1)).
"""
import argparse
import collections
import json
import math
import pathlib
import random
import statistics
import sys

ROOT = pathlib.Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "bench"))
import release_preflight  # noqa: E402


def main():
    p = argparse.ArgumentParser()
    p.add_argument("contract", type=pathlib.Path)
    p.add_argument("--draws", type=int, default=1500)
    p.add_argument("--rounds", type=int, default=12)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--normal", action="store_true")
    p.add_argument("--keep-wikidata-from", type=int, metavar="THREADS")
    a = p.parse_args()
    rng = random.Random(a.seed)
    cells = collections.defaultdict(lambda: collections.defaultdict(dict))
    for line in (a.contract / "runs.jsonl").read_text().splitlines():
        r = json.loads(line)
        cells[r["corpus"], r["threads"]][r["round"]][r["arm"] == "mibz2"] = r
    model = {}
    for key, rounds in cells.items():
        pairs = [v for v in rounds.values() if len(v) == 2]
        logs = [math.log(v[True]["wall"] / v[False]["wall"]) for v in pairs]
        mean, wide = statistics.mean(logs), math.sqrt(len(logs) / (len(logs) - 1))
        keep = a.keep_wikidata_from is not None and key[0] == "wikidata"
        kept = mean if keep and key[1] >= a.keep_wikidata_from else 0.0
        model[key] = pairs, [(x - mean) * wide for x in logs], statistics.stdev(logs), kept
    refused, blamed, invalid = 0, collections.Counter(), collections.Counter()
    for _ in range(a.draws):
        rows = []
        for pairs, residuals, spread, kept in model.values():
            for n in range(a.rounds):
                base = dict(rng.choice(pairs)[False], round=n)
                noise = rng.gauss(0, spread) if a.normal else rng.choice(residuals)
                rows += [base, dict(base, arm="mibz2", wall=base["wall"] * math.exp(kept + noise))]
        v = release_preflight.judge_runs(rows)
        invalid.update(v["problems"])
        failures = v["regressions"] + v["secondary_failures"] + v["memory_failures"]
        refused += not v["pass"]
        blamed.update(" ".join(f.split()[:5]) for f in failures)
    print(f"{refused} of {a.draws} refused ({100 * refused / a.draws:.0f}%), {a.rounds} rounds")
    for name, n in blamed.most_common(12):
        print(f"  {n:5} {name}")
    for name, n in invalid.most_common(3):
        print(f"  INVALID {n:5} {name}")


if __name__ == "__main__":
    main()
