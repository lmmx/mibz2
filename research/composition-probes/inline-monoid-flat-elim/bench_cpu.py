#!/usr/bin/env python3
"""Paired reversed-order benchmark harness using os.wait4 for exact kernel CPU time, wall time, RSS, and minor page faults."""
import math
import os
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BIN = ROOT / "target" / "probe-monoid" / "target" / "release" / "examples" / "monoid_driver"
CORPUS = ROOT / "target" / "corpora" / "wikidata.bz2"

# Student t critical values for 95% two-sided CI (df = 1..30)
T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}

ARM_NAMES = {
    0: "stock",
    1: "inline3_flat",
    2: "inline7_flat",
    3: "inline3_lazy",
    4: "inline7_lazy",
    5: "stock_precopy",
    6: "put_short16",
    7: "put_short32",
    8: "ordered_p16",
    9: "ord_regw_pre",
    10: "ord_nobloat16",
    11: "ord_regw_nb16",
    12: "ord_nobloat32",
}


def run_one(arm: int, route: str, copies: int, meter: int):
    t0 = time.monotonic_ns()
    p = subprocess.Popen(
        [str(BIN), "one", str(CORPUS), str(arm), route, str(copies), str(meter)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    _, status, ru = os.wait4(p.pid, 0)
    proc_wall_ns = time.monotonic_ns() - t0
    out = p.stdout.read().decode()
    err = p.stderr.read().decode()
    p.stdout.close()
    p.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"arm={arm} failed: status={status} stderr={err}")
    line = [l for l in out.splitlines() if l.startswith("ONE\t")][-1]
    parts = line.split("\t")
    decode_wall_ns = int(parts[4])
    timers = [int(x) for x in parts[5:14]]
    cpu_ns = int((ru.ru_utime + ru.ru_stime) * 1e9)
    return {
        "arm": arm,
        "decode_wall_ns": decode_wall_ns,
        "proc_wall_ns": proc_wall_ns,
        "cpu_ns": cpu_ns,
        "maxrss_kib": ru.ru_maxrss,
        "minflt": ru.ru_minflt,
        "form_ns": timers[0],
        "elim_ns": timers[1],
        "bottom_ns": timers[2],
        "seal_ns": timers[3],
        "induced_ns": timers[4],
        "tape_bytes": timers[5],
        "tape_pages": timers[6],
        "fallbacks": timers[7],
        "blocks": timers[8],
    }


def gmean_ci(ratios):
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1))
    t = T95.get(n - 1, 2.0)
    half = t * sd / math.sqrt(n)
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def main():
    route = sys.argv[1]
    copies = int(sys.argv[2])
    rounds = int(sys.argv[3])
    meter = int(sys.argv[4])
    arms = [int(x) for x in sys.argv[5].split(",")]
    out_path = Path(sys.argv[6]) if len(sys.argv) > 6 else None

    # One warmup per arm
    for a in arms:
        run_one(a, route, copies, meter)

    records = []
    for r in range(rounds):
        order = list(arms)
        if r % 2 == 1:
            order.reverse()
        for a in order:
            rec = run_one(a, route, copies, meter)
            rec["round"] = r
            records.append(rec)

    if out_path:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        cols = [
            "round", "arm", "cpu_ns", "decode_wall_ns", "proc_wall_ns",
            "maxrss_kib", "minflt", "form_ns", "elim_ns", "bottom_ns",
            "seal_ns", "induced_ns", "tape_bytes", "tape_pages", "fallbacks", "blocks",
        ]
        with out_path.open("w") as f:
            f.write("\t".join(cols) + "\n")
            for rec in records:
                f.write("\t".join(str(rec[c]) for c in cols) + "\n")

    by_arm = defaultdict(list)
    by_round = defaultdict(dict)
    for rec in records:
        by_arm[rec["arm"]].append(rec)
        by_round[rec["round"]][rec["arm"]] = rec

    print(f"=== PAIRED BENCH route={route} copies={copies} rounds={rounds} meter={meter} ===")
    print(f"{'arm':<18} {'cpu_ms':>8} {'cpu/s0 [95% CI]':>24} {'wall_ms':>8} {'wall/s0 [95% CI]':>24} {'rss_MiB':>8} {'minflt':>8} {'ind_ms':>8}")
    for a in arms:
        xs = by_arm[a]
        cpu_med = statistics.median(x["cpu_ns"] for x in xs) / 1e6
        wall_med = statistics.median(x["decode_wall_ns"] for x in xs) / 1e6
        rss_med = statistics.median(x["maxrss_kib"] for x in xs) / 1024.0
        flt_med = statistics.median(x["minflt"] for x in xs)
        ind_med = statistics.median(x["induced_ns"] for x in xs) / 1e6
        if a == arms[0]:
            cpu_s = "1.000 [base]"
            wall_s = "1.000 [base]"
        else:
            cr = [by_round[r][a]["cpu_ns"] / by_round[r][arms[0]]["cpu_ns"] for r in range(rounds)]
            wr = [by_round[r][a]["decode_wall_ns"] / by_round[r][arms[0]]["decode_wall_ns"] for r in range(rounds)]
            cg, clo, chi = gmean_ci(cr)
            wg, wlo, whi = gmean_ci(wr)
            cpu_s = f"{cg:.4f} [{clo:.4f}, {chi:.4f}]"
            wall_s = f"{wg:.4f} [{wlo:.4f}, {whi:.4f}]"
        name = f"{a}:{ARM_NAMES.get(a, str(a))}"
        print(f"{name:<18} {cpu_med:8.1f} {cpu_s:>24} {wall_med:8.1f} {wall_s:>24} {rss_med:8.1f} {flt_med:8.0f} {ind_med:8.1f}")


if __name__ == "__main__":
    main()
