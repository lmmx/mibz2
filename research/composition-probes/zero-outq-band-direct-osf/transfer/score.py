"""Read-only scoring of the frozen pairs, with no outlier policy."""

import argparse
import csv
import math
import os
import statistics as st

from data import ARMS, metadata
from measure import GROUPS, schedule, trial_file

CRIT = {4: 3.182446305, 10: 2.262157163}


def metric(row, key):
    if key == "cpu":
        return (float(row["user_s"]) + float(row["sys_s"])) * 1e3
    if key == "api_cpu":
        return (int(row["utick"]) + int(row["stick"])) * 1e3 / os.sysconf("SC_CLK_TCK")
    if key == "busy":
        return float(row["cgroup_usec"]) / 1e3 - metric(row, "cpu")
    if key == "gb_s":
        return float(row["length"]) / float(row["api_ns"])
    if key.endswith("_ns"):
        return float(row[key]) / 1e6
    if key.endswith("_s"):
        return float(row[key]) * 1e3
    return float(row[key])


def pairs(index):
    name, width, rounds = GROUPS[index]
    want = metadata([name])[name]
    with trial_file(name, width).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == (rounds + 1) * len(ARMS)
    seq = iter(rows)
    result = {a: [] for a in ARMS}
    for r, order in schedule(index, rounds):
        for pos, arm in enumerate(order):
            row = next(seq)
            assert (row["name"], int(row["width"]), int(row["round"]), int(row["position"]),
                    row["arm"]) == (name, width, r, pos, arm)
            assert (int(row["length"]), int(row["fold"])) == want
            assert 0 < int(row["api_ns"]) <= int(row["through_ns"]) <= int(row["elapsed_ns"])
            if r != -1:
                result[arm].append(row)
    return result


def compare(data, candidate, baseline, key):
    ratios = [math.log(metric(x, key) / metric(y, key))
              for x, y in zip(data[candidate], data[baseline])]
    mean = st.mean(ratios)
    half = CRIT[len(ratios)] * st.stdev(ratios) / math.sqrt(len(ratios))
    return (math.exp(mean), math.exp(mean - half), math.exp(mean + half),
            sum(r < 0 for r in ratios))


def med(data, arm, key):
    return st.median(metric(row, key) for row in data[arm])


def show(index):
    name, width, rounds = GROUPS[index]
    data = pairs(index)
    print("group", name, width, rounds)
    keys = ["api_ns", "through_ns", "elapsed_ns", "gb_s", "api_cpu", "cpu", "user_s",
            "sys_s", "rss_kib", "minor", "major", "minflt", "majflt", "nivcsw", "busy"]
    print("median arm api_ms through_ms elapsed_ms GB_s api_CPU_ms CPU_ms user_ms sys_ms "
          "rss_KiB api_minflt api_majflt minflt majflt involuntary_ctx outside_CPU_ms")
    for arm in ARMS:
        print("median", arm, *(f"{med(data, arm, k):.3f}" for k in keys))
    print("ratio arm control metric gmean lo95 hi95 wins")
    checks = [("legacy", "stock"), ("ew", "stock"), ("vm", "stock")]
    checks.extend((arm, ctl) for arm in ["late", "early"] for ctl in ["stock", "ew", "legacy"])
    for arm, ctl in checks:
        for key in (["api_ns", "through_ns", "cpu", "api_cpu", "rss_kib"] if index == 0
                    else ["api_ns", "cpu"]):
            ratio, low, high, wins = compare(data, arm, ctl, key)
            print("ratio", arm, ctl, key, f"{ratio:.6f} {low:.6f} {high:.6f}", wins)
    if index == 0:
        best = min(["ew", "legacy"], key=lambda a: compare(data, a, "stock", "api_ns")[0])
        for a in ["late", "early"]:
            ratio, _, high, _ = compare(data, a, "stock", "api_ns")
            rss = med(data, a, "rss_kib") / med(data, "stock", "rss_kib")
            precursor = compare(data, a, best, "api_ns")[0]
            passes = high < 1 and ratio <= .95 and rss <= 1.025 and precursor < 1
            print("screen", a, "pass" if passes else "hold", "fastest", best,
                  "vs_best", f"{precursor:.6f}", "rss_vs_stock", f"{rss:.6f}")
    print()


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("group", nargs="*", type=int)
    opts = parser.parse_args()
    for i in opts.group or range(len(GROUPS)):
        show(i)
