#!/usr/bin/env python3
"""Summarize run_screen.py JSONL into paired geometric-mean ratio tables."""

import json
import math
import sys
from collections import defaultdict
from pathlib import Path

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571,
    6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228,
    11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145, 15: 2.131,
    16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def paired(num: list[float], den: list[float]) -> tuple[float, float, float]:
    n = len(num)
    logs = [math.log(max(a, 1e-12) / max(b, 1e-12)) for a, b in zip(num, den)]
    mean = sum(logs) / n
    if n < 2:
        v = math.exp(mean)
        return v, v, v
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 1.96)
    return math.exp(mean), math.exp(mean - t * se), math.exp(mean + t * se)


def med(xs: list[float]) -> float:
    s = sorted(xs)
    m = len(s) // 2
    return s[m] if len(s) % 2 == 1 else 0.5 * (s[m - 1] + s[m])


def fmt_r(r: tuple[float, float, float]) -> str:
    return f"{r[0]:.3f} [{r[1]:.3f}, {r[2]:.3f}]"


def main() -> None:
    if len(sys.argv) < 2:
        sys.exit("usage: summarize.py OUT.jsonl [REF_ARM]")
    path = Path(sys.argv[1])
    ref = sys.argv[2] if len(sys.argv) > 2 else "0.5.43"
    rows = [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
    cells = defaultdict(lambda: defaultdict(dict))
    arms_seen = []
    for row in rows:
        key = (row["corpus"], row["mode"], row["threads"], row["sim_cores"])
        arm = row["arm"]
        if arm not in arms_seen:
            arms_seen.append(arm)
        cells[key][arm][row["round"]] = row

    print(f"Reference arm: {ref}")
    for key in sorted(cells.keys(), key=lambda k: (k[1], k[2], k[3] or 0, k[0])):
        corpus, mode, threads, sim = key
        by_arm = cells[key]
        if ref not in by_arm:
            continue
        common_rounds = sorted(set.intersection(*(set(by_arm[a].keys()) for a in arms_seen if a in by_arm)))
        print(f"\n### {corpus} | mode={mode} | T={threads} | sim_cores={sim} | n={len(common_rounds)}")
        print("| arm | wall ms (med) | CPU ms (med) | RSS MiB (med) | wall / ref [95% CI] | CPU / ref [95% CI] | RSS / ref |")
        print("|---|--:|--:|--:|---|---|--:|")
        ref_w = [by_arm[ref][r]["wall_s"] for r in common_rounds]
        ref_c = [by_arm[ref][r]["cpu_s"] for r in common_rounds]
        ref_m = [by_arm[ref][r]["rss_kib"] / 1024.0 for r in common_rounds]
        for arm in arms_seen:
            if arm not in by_arm:
                continue
            w = [by_arm[arm][r]["wall_s"] for r in common_rounds]
            c = [by_arm[arm][r]["cpu_s"] for r in common_rounds]
            m = [by_arm[arm][r]["rss_kib"] / 1024.0 for r in common_rounds]
            wr = "1.000" if arm == ref else fmt_r(paired(w, ref_w))
            cr = "1.000" if arm == ref else fmt_r(paired(c, ref_c))
            mr = "1.000" if arm == ref else f"{paired(m, ref_m)[0]:.3f}"
            print(f"| {arm} | {med(w)*1000:.2f} | {med(c)*1000:.2f} | {med(m):.1f} | {wr} | {cr} | {mr} |")


if __name__ == "__main__":
    main()
