#!/usr/bin/env python3
"""Post-hoc reading of the pool-thread-counters bundle (decoder-composition--pool-contention-competitor).

Reads `raw_runs.jsonl` from bundle pool-thread-counters/run-20261208T112903Z.tar.gz on the evidence
branch (sha256 0504257c...818f; pin 5ba9b1e5) and prints the quantities the post-hoc reading in
README.md quotes. Exploratory: none of these comparisons was frozen before that run, so they are
leads for the injection test, not verdicts.

Usage: python3 -I posthoc.py RAW_RUNS_JSONL
"""
import collections
import json
import random
import statistics as st
import sys

ARMS = ("PCa0nL", "PW9Ca0nL", "Ca0nL")
MB = 64 / 1e6  # one counted line in MB


def imc_event(row, event):
    """Bytes of one memory-controller event over the timed decode, less its idle rate (as the frozen scorer)."""
    m, idle = row["imc"], row["imc_idle"]
    return m[event]["bytes"] - idle["event_rate_bps"][event] * row["child"]["wall"]


def boot_ci(diffs, seed=20261208, n=4000):
    rng = random.Random(seed)
    meds = sorted(st.median(rng.choice(diffs) for _ in diffs) for _ in range(n))
    return meds[int(0.025 * n)], meds[int(0.975 * n)]


def main(path):
    rows = [json.loads(line) for line in open(path)]
    by = collections.defaultdict(dict)  # (arm, pass) -> round -> row
    for r in rows:
        by[(r["arm"], r["pass"])][r["round"]] = r

    def per_round(arm, ps, f):
        return {k: f(v) for k, v in by[(arm, ps)].items()}

    def report(label, arm_a, arm_b, ps, f, unit):
        a, b = per_round(arm_a, ps, f), per_round(arm_b, ps, f)
        common = sorted(set(a) & set(b))
        d = [a[k] - b[k] for k in common]
        lo, hi = boot_ci(d)
        print(f"{label}: {arm_a} {st.median(a.values()):.1f} {unit}, {arm_b} {st.median(b.values()):.1f} {unit}; "
              f"paired median diff {st.median(d):+.1f} [{lo:+.1f}, {hi:+.1f}] (n={len(d)}, bootstrap of the median)")

    def parts_sum(role_pred, part, idx):
        def f(r):
            p = r["child"]["parts"]
            return sum(t["parts"][part]["values"][idx] for t in p["threads"] if role_pred(t["name"]) and part in t["parts"]) * MB
        return f

    def per_block(part, idx):
        def f(r):
            ts = [t for t in r["child"]["parts"]["threads"] if t["name"].startswith("pool-")]
            lines = sum(t["parts"][part]["values"][idx] for t in ts)
            wins = sum(t["parts"][part]["windows"] for t in ts)
            return lines * 64 / wins / 1e3
        return f

    worker = lambda n: n.startswith("pool-")
    caller = lambda n: n == "main"
    print("# 1. Memory-controller bytes over the timed decode, uncounted cells, idle-corrected (GB)")
    for ev in ("uncore_imc/data_reads/", "uncore_imc/data_writes/"):
        report(f"  {ev}", "PCa0nL", "PW9Ca0nL", "", lambda r, ev=ev: imc_event(r, ev) / 1e9 * 1000, "MB")
    out = rows[0]["child"]["out"]
    print(f"  decoded output per decode: {out / 1e6:.1f} MB")
    print("# 2. The walk's L2 traffic per invert window (one Open block), workers only (KB per block)")
    report("  invert L2 prefetch requests missing L2 (H3 L2_RQSTS.PF_MISS)", "PCa0nL", "PW9Ca0nL", "H3", per_block("invert", 3), "KB")
    report("  invert demand data reads missing L3 (H3 OFFCORE_REQUESTS.L3_MISS_DEMAND_DATA_RD)", "PCa0nL", "PW9Ca0nL", "H3", per_block("invert", 4), "KB")
    report("  invert L2 non-silent evictions (H3 L2_LINES_OUT.NON_SILENT)", "PCa0nL", "PW9Ca0nL", "H3", per_block("invert", 2), "KB")
    report("  invert offcore data reads, demand and prefetch (H2 OFFCORE_REQUESTS.ALL_DATA_RD)", "PCa0nL", "PW9Ca0nL", "H2", per_block("invert", 3), "KB")
    report("  invert LLC misses (H2 LONGEST_LAT_CACHE.MISS)", "PCa0nL", "PW9Ca0nL", "H2", per_block("invert", 2), "KB")
    print("# 3. L2 prefetch requests missing L2 by part, whole decode (MB)")
    for part in ("read", "front", "invert", "finish"):
        report(f"  workers {part}", "PCa0nL", "PW9Ca0nL", "H3", parts_sum(worker, part, 3), "MB")
    report("  caller other (delivery and fold)", "PCa0nL", "PW9Ca0nL", "H3", parts_sum(caller, "other", 3), "MB")
    print("# 4. Waiting blocks as victims: the caller's delivery reads (MB)")
    report("  caller other offcore data reads (H2)", "PCa0nL", "PW9Ca0nL", "H2", parts_sum(caller, "other", 3), "MB")
    report("  caller other LLC misses (H2)", "PCa0nL", "PW9Ca0nL", "H2", parts_sum(caller, "other", 2), "MB")
    print("# 5. L3 fills (LLC misses) by role and part, whole decode (MB)")
    for part in ("read", "front", "invert", "finish", "other"):
        report(f"  workers {part}", "PCa0nL", "PW9Ca0nL", "H2", parts_sum(worker, part, 2), "MB")
    print("# 6. The oracle stores the walk borrows in this cell")
    c = rows[0]["child"]
    sb = c["store_bytes_scmr"]
    print(f"  construction store {sb[1] / 1e6:.1f} MB over {c['store_distinct_scmr'][1]} distinct Open blocks; "
          f"supplied codes store {c['crossing']['store_bytes'] / 1e6:.1f} MB; replays {c['c_timed']['replayed']} "
          f"(= {c['c_timed']['replayed'] / c['store_distinct_scmr'][1]:.0f} copies); logical store bytes per decode "
          f"{(sb[1] + c['crossing']['store_bytes']) * c['c_timed']['replayed'] / c['store_distinct_scmr'][1] / 1e6:.1f} MB")


if __name__ == "__main__":
    main(sys.argv[1])
