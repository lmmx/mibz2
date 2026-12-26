#!/usr/bin/env python3
"""Run matched internal vs public BzReader::parallel_in_memory reconciliation and variant comparisons."""
import argparse
import json
import math
import os
import statistics
import subprocess
import sys
from pathlib import Path


def run_one(exe: str, mode: str, warm: str, threads: int, corpus: str, reps: int = 1) -> dict:
    p = subprocess.run(
        [exe, "--bench", mode, warm, str(threads), corpus, str(reps)],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(p.stdout.strip().splitlines()[-1])


def gmean_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(x) for x in ratios]
    m = statistics.mean(logs)
    if len(logs) < 2:
        v = math.exp(m)
        return v, v, v
    sd = statistics.stdev(logs)
    # 95% approx t-crit for n<=20
    t_table = {2: 12.706, 3: 4.303, 4: 3.182, 5: 2.776, 6: 2.571, 7: 2.447, 8: 2.365,
               9: 2.306, 10: 2.262, 11: 2.228, 12: 2.201, 13: 2.179, 14: 2.160, 15: 2.145, 16: 2.131}
    t = t_table.get(len(logs), 1.96)
    hw = t * sd / math.sqrt(len(logs))
    return math.exp(m), math.exp(m - hw), math.exp(m + hw)


def summarize(rows: list[dict], key: str) -> dict:
    vals = [r[key] for r in rows]
    return {
        "median": round(statistics.median(vals), 4),
        "min": round(min(vals), 4),
        "max": round(max(vals), 4),
        "mean": round(statistics.mean(vals), 4),
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--arms", nargs="+", required=True, help="label=exe")
    ap.add_argument("--modes", nargs="+", default=[
        "internal_endpoint", "public_endpoint", "public_endpoint_split",
        "internal_abhash", "public_abhash", "public_read_abhash", "abhash_only"
    ])
    ap.add_argument("--warms", nargs="+", default=["warm", "fresh"])
    ap.add_argument("--threads", type=int, default=4)
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--rounds", type=int, default=10)
    ap.add_argument("--reps", type=int, default=1)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    arms = [tuple(a.split("=", 1)) for a in args.arms]
    all_rows = []
    hashes = {}

    for mode in args.modes:
        for warm in args.warms:
            if mode == "abhash_only" and warm == "fresh":
                continue
            for r in range(args.rounds):
                order = arms if r % 2 == 0 else list(reversed(arms))
                for label, exe in order:
                    row = run_one(exe, mode, warm, args.threads, args.corpus, args.reps)
                    row["arm"] = label
                    row["round"] = r
                    row["corpus"] = os.path.basename(args.corpus)
                    hkey = (mode, row["bytes"])
                    if hkey in hashes and hashes[hkey] != row["hash"]:
                        raise SystemExit(f"HASH MISMATCH {label} {mode}: {row['hash']} != {hashes[hkey]}")
                    hashes[hkey] = row["hash"]
                    all_rows.append(row)

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with out_path.open("w") as f:
        for row in all_rows:
            f.write(json.dumps(row) + "\n")

    print(f"=== {os.path.basename(args.corpus)} threads={args.threads} rounds={args.rounds} reps={args.reps} ===")
    print(f"{'arm':16s} {'mode':22s} {'cond':6s} {'wall_ms':>9s} {'cpu_ms':>9s} {'new_ms':>8s} {'drn_ms':>8s} {'drp_ms':>8s} {'minflt':>7s} {'rss_kb':>8s} {'hits':>5s} {'miss':>5s} {'mdec':>5s} {'wdec':>5s}")
    for mode in args.modes:
        for warm in args.warms:
            if mode == "abhash_only" and warm == "fresh":
                continue
            for label, _ in arms:
                sub = [x for x in all_rows if x["arm"] == label and x["mode"] == mode and x["warm"] == (warm == "warm")]
                if not sub:
                    continue
                w = statistics.median(x["wall_ms"] for x in sub) / args.reps
                c = statistics.median(x["cpu_ms"] for x in sub) / args.reps
                nw = statistics.median(x.get("new_ms", 0.0) for x in sub) / args.reps
                dr = statistics.median(x.get("drain_ms", 0.0) for x in sub) / args.reps
                dp = statistics.median(x.get("drop_ms", 0.0) for x in sub) / args.reps
                mf = int(statistics.median(x["minflt"] for x in sub))
                rs = int(statistics.median(x["rss_kb"] for x in sub))
                hi = int(statistics.median(x.get("pool_hits", 0) for x in sub))
                ms = int(statistics.median(x.get("pool_misses", 0) for x in sub))
                md = int(statistics.median(x.get("main_decoded", 0) for x in sub))
                wd = int(statistics.median(x.get("worker_decoded", 0) for x in sub))
                print(f"{label:16s} {mode:22s} {warm:6s} {w:9.3f} {c:9.3f} {nw:8.3f} {dr:8.3f} {dp:8.3f} {mf:7d} {rs:8d} {hi:5d} {ms:5d} {md:5d} {wd:5d}")

    if len(arms) >= 2:
        base_label = arms[0][0]
        print("\n=== PAIRED RATIOS (cand / " + base_label + ") ===")
        for mode in args.modes:
            for warm in args.warms:
                if mode == "abhash_only" and warm == "fresh":
                    continue
                b_by_r = {x["round"]: x for x in all_rows if x["arm"] == base_label and x["mode"] == mode and x["warm"] == (warm == "warm")}
                for label, _ in arms[1:]:
                    c_by_r = {x["round"]: x for x in all_rows if x["arm"] == label and x["mode"] == mode and x["warm"] == (warm == "warm")}
                    common = sorted(set(b_by_r) & set(c_by_r))
                    if not common:
                        continue
                    w_gm, w_lo, w_hi = gmean_ci([c_by_r[r]["wall_ms"] / b_by_r[r]["wall_ms"] for r in common])
                    c_gm, c_lo, c_hi = gmean_ci([c_by_r[r]["cpu_ms"] / b_by_r[r]["cpu_ms"] for r in common if b_by_r[r]["cpu_ms"] > 0 and c_by_r[r]["cpu_ms"] > 0])
                    wins = sum(1 for r in common if c_by_r[r]["wall_ms"] < b_by_r[r]["wall_ms"])
                    print(f"  {label:16s} {mode:22s} {warm:6s} wall={w_gm:.4f} [{w_lo:.4f}, {w_hi:.4f}] wins={wins}/{len(common)} cpu={c_gm:.4f}")


if __name__ == "__main__":
    main()
