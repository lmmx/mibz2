#!/usr/bin/env python3
"""Paired alternating benchmark runner for Investigation A:
decoder-composition--reuse-memory-between-decodes.

Runs each arm in a fresh OS subprocess (cold process state) across 5 alternating rounds,
separating first call (construct + call 0) from repeat calls on:
  1. Large file: 1x wikidata.bz2 (209.7 MB decoded, 431 blocks, 12 streams)
  2. Many small files: 128 mixed .bz2 files (~24 MB decoded)
  3. Sysfs topology caching microbenchmark

Always run under `flock /tmp/mibz2-heavy.lock`!
"""

import hashlib
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT_DIR = Path(__file__).resolve().parent / "data"
BIN = ROOT / "target" / "release" / "examples" / "reuse_bench"
WINDOWS_DIR = Path("/tmp/mibz2-bench-data/windows/wikidata-20261019")
WORK_DATA = Path("/tmp/mibz2-inv-a-data")
WIKIDATA_BZ2 = WORK_DATA / "wikidata.bz2"
SMALL_DIR = WORK_DATA / "small128"

LARGE_ARMS = [
    "B0_baseline_par",
    "B1_fresh_direct",
    "O_caller_slice",
    "D_reusable_vec",
    "DO_slice",
    "DO_buf",
    "DO_vec_resize",
    "DO_vec_copy",
    "DO_slice_safe",
]

SMALL_ARMS = [
    "B0_baseline_par",
    "B0_baseline_seq",
    "B1_fresh_direct",
    "O_caller_slice",
    "D_reusable_vec",
    "DO_slice",
    "DO_buf",
    "DO_vec_resize",
    "DO_vec_copy",
    "DO_slice_safe",
]


def ensure_corpora() -> None:
    WORK_DATA.mkdir(parents=True, exist_ok=True)
    spec = json.loads((ROOT / "bench" / "wikidata.json").read_text())
    if not WIKIDATA_BZ2.exists() or hashlib.sha256(WIKIDATA_BZ2.read_bytes()).hexdigest() != spec["corpus_sha256"]:
        subprocess.run(
            [str(BIN), "--build-wikidata", str(WINDOWS_DIR), str(WIKIDATA_BZ2)],
            check=True,
        )
        got = hashlib.sha256(WIKIDATA_BZ2.read_bytes()).hexdigest()
        assert got == spec["corpus_sha256"], f"wikidata SHA-256 mismatch: {got} != {spec['corpus_sha256']}"
        print(f"Verified wikidata.bz2 SHA-256: {got}", flush=True)
    else:
        print(f"Reusing verified wikidata.bz2 ({WIKIDATA_BZ2.stat().st_size} B)", flush=True)

    if not SMALL_DIR.exists() or len(list(SMALL_DIR.glob("*.bz2"))) != 128:
        if SMALL_DIR.exists():
            for p in SMALL_DIR.glob("*.bz2"):
                p.unlink()
        subprocess.run(
            [str(BIN), "--build-small", str(WIKIDATA_BZ2), str(SMALL_DIR)],
            check=True,
        )
    else:
        print(f"Reusing 128 small files in {SMALL_DIR}", flush=True)


def run_cmd(args: list[str]) -> dict:
    out = subprocess.check_output(args, text=True)
    return json.loads(out.strip().splitlines()[-1])


def med_iqr(vals: list[float]) -> tuple[float, float, float]:
    s = sorted(vals)
    n = len(s)
    med = statistics.median(s)
    q1 = s[n // 4]
    q3 = s[(3 * n) // 4]
    return med, q1, q3


def main() -> None:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    ensure_corpora()

    rounds = int(os.environ.get("ROUNDS", "5"))
    threads = int(os.environ.get("THREADS", "4"))
    large_repeats = int(os.environ.get("LARGE_REPEATS", "4"))
    small_passes = int(os.environ.get("SMALL_PASSES", "3"))

    # 1. Sysfs microbenchmark (5 fresh processes)
    sysfs_rows = []
    for r in range(rounds):
        rec = run_cmd([str(BIN), "--bench-sysfs", "50"])
        rec["round"] = r
        sysfs_rows.append(rec)
    (OUT_DIR / "sysfs.jsonl").write_text("\n".join(json.dumps(x) for x in sysfs_rows) + "\n")

    # 2. Large file paired alternating rounds
    large_rows = []
    ref_large_hash = None
    ref_large_bytes = None
    for r in range(rounds):
        order = LARGE_ARMS if r % 2 == 0 else list(reversed(LARGE_ARMS))
        print(f"[large] round {r+1}/{rounds} ({'fwd' if r % 2 == 0 else 'rev'})", flush=True)
        for arm in order:
            rec = run_cmd([
                str(BIN),
                "--bench-large",
                arm,
                str(WIKIDATA_BZ2),
                str(threads),
                str(large_repeats),
            ])
            rec["round"] = r
            if ref_large_hash is None:
                ref_large_hash = rec["hash"]
                ref_large_bytes = rec["out_bytes"]
            else:
                assert rec["hash"] == ref_large_hash, f"LARGE HASH MISMATCH on {arm}: {rec['hash']} != {ref_large_hash}"
                assert rec["out_bytes"] == ref_large_bytes
            large_rows.append(rec)
    (OUT_DIR / "large.jsonl").write_text("\n".join(json.dumps(x) for x in large_rows) + "\n")

    # 3. Many small files paired alternating rounds
    small_rows = []
    ref_small_hash = None
    ref_small_bytes = None
    for r in range(rounds):
        order = SMALL_ARMS if r % 2 == 0 else list(reversed(SMALL_ARMS))
        print(f"[small] round {r+1}/{rounds} ({'fwd' if r % 2 == 0 else 'rev'})", flush=True)
        for arm in order:
            rec = run_cmd([
                str(BIN),
                "--bench-small",
                arm,
                str(SMALL_DIR),
                str(threads),
                str(small_passes),
            ])
            rec["round"] = r
            if ref_small_hash is None:
                ref_small_hash = rec["hash"]
                ref_small_bytes = rec["out_bytes"]
            else:
                assert rec["hash"] == ref_small_hash, f"SMALL HASH MISMATCH on {arm}: {rec['hash']} != {ref_small_hash}"
                assert rec["out_bytes"] == ref_small_bytes
            small_rows.append(rec)
    (OUT_DIR / "small.jsonl").write_text("\n".join(json.dumps(x) for x in small_rows) + "\n")

    # Summarize
    print("\n=== SYSFS TOPOLOGY CACHE (5 fresh procs, 50 warm iters each) ===")
    for key in [
        "uncached_sysfs_med_us",
        "cached_plan_cold_us",
        "cached_plan_warm_med_us",
        "stream_decoder_new_med_us",
        "parallel_decoder_new_med_us",
    ]:
        med, q1, q3 = med_iqr([x[key] for x in sysfs_rows])
        print(f"  {key:28s}: {med:8.2f} us  [{q1:.2f}, {q3:.2f}]")

    print(f"\n=== LARGE FILE: 1x wikidata.bz2 ({ref_large_bytes:,} B, hash={ref_large_hash}, t={threads}, {rounds} rounds x {large_repeats} repeats) ===")
    print(f"{'Arm':18s} | {'Ctor ms':>8s} | {'First ms (IQR)':>21s} | {'Repeat ms (IQR)':>21s} | {'1st Flt':>7s} | {'Rep Flt':>7s} | {'1st Sys':>7s} | {'Rep Sys':>7s} | {'RSS MB':>6s}")
    print("-" * 124)
    summary = {"large": {}, "small": {}, "sysfs": {}}
    for arm in LARGE_ARMS:
        rows = [x for x in large_rows if x["arm"] == arm]
        ctor = med_iqr([x["construct_us"] / 1000.0 for x in rows])
        first = med_iqr([x["first_total_us"] / 1000.0 for x in rows])
        rep_walls = [statistics.median([it["wall_us"] for it in x["repeats"]]) / 1000.0 for x in rows]
        rep = med_iqr(rep_walls)
        f_flt = statistics.median([x["construct_minflt"] + x["first_minflt"] for x in rows])
        r_flt = statistics.median([statistics.mean([it["minflt"] for it in x["repeats"]]) for x in rows])
        f_sys = statistics.median([(x["construct_stime_us"] + x["first_stime_us"]) / 1000.0 for x in rows])
        r_sys = statistics.median([statistics.mean([it["stime_us"] for it in x["repeats"]]) / 1000.0 for x in rows])
        f_usr = statistics.median([(x["construct_utime_us"] + x["first_utime_us"]) / 1000.0 for x in rows])
        r_usr = statistics.median([statistics.mean([it["utime_us"] for it in x["repeats"]]) / 1000.0 for x in rows])
        rss = statistics.median([x["ru_maxrss_kb"] / 1024.0 for x in rows])
        print(
            f"{arm:18s} | {ctor[0]:8.2f} | {first[0]:6.1f} [{first[1]:5.1f},{first[2]:5.1f}] | "
            f"{rep[0]:6.1f} [{rep[1]:5.1f},{rep[2]:5.1f}] | {f_flt:7.0f} | {r_flt:7.0f} | "
            f"{f_sys:6.1f}ms | {r_sys:6.1f}ms | {rss:6.1f}"
        )
        summary["large"][arm] = {
            "ctor_ms": ctor,
            "first_total_ms": first,
            "repeat_ms": rep,
            "first_minflt": f_flt,
            "repeat_minflt": r_flt,
            "first_utime_ms": f_usr,
            "repeat_utime_ms": r_usr,
            "first_stime_ms": f_sys,
            "repeat_stime_ms": r_sys,
            "rss_mb": rss,
            "hash": ref_large_hash,
            "out_bytes": ref_large_bytes,
        }

    print(f"\n=== MANY SMALL FILES: 128 files ({ref_small_bytes:,} B, hash={ref_small_hash}, t={threads}, {rounds} rounds x {small_passes} repeat passes) ===")
    print(f"{'Arm':18s} | {'Ctor ms':>8s} | {'File0 ms':>8s} | {'Pass0 ms (IQR)':>21s} | {'Repeat ms (IQR)':>21s} | {'P0 Flt':>7s} | {'Rep Flt':>7s} | {'P0 Sys':>7s} | {'Rep Sys':>7s} | {'RSS MB':>6s}")
    print("-" * 136)
    for arm in SMALL_ARMS:
        rows = [x for x in small_rows if x["arm"] == arm]
        ctor = med_iqr([x["construct_us"] / 1000.0 for x in rows])
        f0 = med_iqr([x["file0_us"] / 1000.0 for x in rows])
        p0 = med_iqr([x["pass0_total_us"] / 1000.0 for x in rows])
        rep_walls = [statistics.median([it["wall_us"] for it in x["repeats"]]) / 1000.0 for x in rows]
        rep = med_iqr(rep_walls)
        p0_flt = statistics.median([x["construct_minflt"] + x["pass0_minflt"] for x in rows])
        r_flt = statistics.median([statistics.mean([it["minflt"] for it in x["repeats"]]) for x in rows])
        p0_sys = statistics.median([x["pass0_stime_us"] / 1000.0 for x in rows])
        r_sys = statistics.median([statistics.mean([it["stime_us"] for it in x["repeats"]]) / 1000.0 for x in rows])
        p0_usr = statistics.median([x["pass0_utime_us"] / 1000.0 for x in rows])
        r_usr = statistics.median([statistics.mean([it["utime_us"] for it in x["repeats"]]) / 1000.0 for x in rows])
        rss = statistics.median([x["ru_maxrss_kb"] / 1024.0 for x in rows])
        print(
            f"{arm:18s} | {ctor[0]:8.2f} | {f0[0]:8.2f} | {p0[0]:6.1f} [{p0[1]:5.1f},{p0[2]:5.1f}] | "
            f"{rep[0]:6.1f} [{rep[1]:5.1f},{rep[2]:5.1f}] | {p0_flt:7.0f} | {r_flt:7.0f} | "
            f"{p0_sys:6.1f}ms | {r_sys:6.1f}ms | {rss:6.1f}"
        )
        summary["small"][arm] = {
            "ctor_ms": ctor,
            "file0_ms": f0,
            "pass0_total_ms": p0,
            "repeat_ms": rep,
            "pass0_minflt": p0_flt,
            "repeat_minflt": r_flt,
            "pass0_utime_ms": p0_usr,
            "repeat_utime_ms": r_usr,
            "pass0_stime_ms": p0_sys,
            "repeat_stime_ms": r_sys,
            "rss_mb": rss,
            "hash": ref_small_hash,
            "out_bytes": ref_small_bytes,
        }

    for key in [
        "uncached_sysfs_med_us",
        "cached_plan_cold_us",
        "cached_plan_warm_med_us",
        "stream_decoder_new_med_us",
        "parallel_decoder_new_med_us",
    ]:
        summary["sysfs"][key] = med_iqr([x[key] for x in sysfs_rows])

    (OUT_DIR / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    print(f"\nSaved raw results and summary to {OUT_DIR}", flush=True)


if __name__ == "__main__":
    main()
