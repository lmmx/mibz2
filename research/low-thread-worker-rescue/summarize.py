#!/usr/bin/env python3
"""Score the six-round local diagnostic without granting adoption."""

import json
import math
from pathlib import Path
import statistics
import sys


def interval(values):
    """Return paired geometric ratio and two-sided Student-t interval (df=5)."""
    assert len(values) == 6 and all(v > 0 for v in values)
    logs = [math.log(v) for v in values]
    mean = statistics.mean(logs)
    half = 2.5705818366 * statistics.stdev(logs) / math.sqrt(6)
    return [math.exp(mean), math.exp(mean - half), math.exp(mean + half)]


def main():
    """Validate the full paired grid and emit all contrasts and diagnostics."""
    out = Path(sys.argv[1])
    rows = [json.loads(line) for line in (out / "timed.jsonl").read_text().splitlines()]
    assert len(rows) == 7 * 3 * 3 * 6
    cells = {}
    for row in rows:
        assert not row["err"]
        arm = row["arm"].rsplit("ab-", 1)[-1]
        key = row["corpus"].removesuffix(".bz2"), row["threads"], arm
        cell = cells.setdefault(key, {})
        assert row["round"] not in cell
        cell[row["round"]] = row
    results = []
    for corpus in ("wikidata", "text", "records", "random", "pattern", "onebyte", "runs"):
        for threads in (1, 2, 3):
            base = cells[corpus, threads, "base"]
            for arm in ("candidate", "full"):
                cand = cells[corpus, threads, arm]
                assert len(base) == len(cand) == 6 and cand.keys() == base.keys()
                assert len({(r["hash"], r["out"]) for r in [*base.values(), *cand.values()]}) == 1
                item = dict(corpus=corpus, threads=threads, arm=arm)
                for metric in ("wall", "cpu", "rss_kb"):
                    item[metric] = interval([cand[r][metric] / base[r][metric] for r in base])
                    item[f"base_{metric}"] = statistics.median(r[metric] for r in base.values())
                    item[f"candidate_{metric}"] = statistics.median(
                        r[metric] for r in cand.values()
                    )
                item["rss_median_ratio"] = statistics.median(
                    cand[r]["rss_kb"] / base[r]["rss_kb"] for r in base
                )
                results.append(item)
    candidate = [r for r in results if r["arm"] == "candidate"]
    primary = [r for r in candidate if r["corpus"] in ("wikidata", "text")]
    secondary = [r for r in candidate if r not in primary]
    gain = any(
        r["corpus"] == "wikidata"
        and r["threads"] in (2, 3)
        and min(r["wall"][2], r["cpu"][2]) < 1
        and r["rss_median_ratio"] <= 0.9
        for r in primary
    )
    losses = [r for r in primary if max(r["wall"][1], r["cpu"][1]) > 1]
    secondary_losses = [r for r in secondary if max(r["wall"][0], r["cpu"][0]) > 1.05]
    memory_losses = [r for r in candidate if r["rss_median_ratio"] > 1.10]
    summary = dict(
        local_criteria_met=gain and not (losses or secondary_losses or memory_losses),
        useful_gain=gain,
        primary_losses=losses,
        secondary_losses=secondary_losses,
        memory_losses=memory_losses,
        results=results,
        max_throttled_ms=max(r.get("throttled_ms") or 0 for r in rows),
        rows_throttled=sum(bool(r.get("throttled_ms")) for r in rows),
    )
    (out / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    for r in candidate:
        print(
            r["corpus"],
            r["threads"],
            "wall",
            [round(x, 4) for x in r["wall"]],
            "cpu",
            [round(x, 4) for x in r["cpu"]],
            "rss",
            round(r["rss_median_ratio"], 4),
        )
    print("Local criteria met:", summary["local_criteria_met"])


if __name__ == "__main__":
    main()
