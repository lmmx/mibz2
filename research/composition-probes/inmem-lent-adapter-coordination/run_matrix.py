#!/usr/bin/env python3
"""Run matched internal vs public comparison matrix and print stage breakdown."""
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

EXPECTED_X4_LEN = 838_800_784
EXPECTED_X4_BLOCKS = 1_724
EXPECTED_X4_ENDS = "0000000000042fc4"
EXPECTED_X4_HASH = "0bb184f44d120804"


def run_cmd(exe, mode, threads, corpus, reps, cond, x4=True, workers=None):
    env = os.environ.copy()
    env["PROBE_CONDITION"] = cond
    env["PROBE_X4"] = "1" if x4 else "0"
    if workers is not None:
        env["PROBE_WORKERS"] = str(workers)
    out = subprocess.check_output(
        [str(exe), mode, str(threads), str(corpus), str(reps)],
        env=env,
        text=True,
    )
    rows = [json.loads(line) for line in out.strip().splitlines() if line.strip()]
    for r in rows:
        if x4 and Path(corpus).name == "wikidata.bz2":
            assert r["bytes"] == EXPECTED_X4_LEN, r
            assert r["blocks"] == EXPECTED_X4_BLOCKS, r
            if mode != "hash_only":
                assert r["ends"] == EXPECTED_X4_ENDS, r
            if r["hash"] is not None:
                assert r["hash"] == EXPECTED_X4_HASH, r
            assert not r["fallback"], r
    return rows


def main():
    exe = Path(sys.argv[1])
    corpus = Path(sys.argv[2])
    threads = int(sys.argv[3]) if len(sys.argv) > 3 else 4
    out_jsonl = Path(sys.argv[4]) if len(sys.argv) > 4 else None
    fresh_reps = int(os.environ.get("FRESH_REPS", "5"))
    warm_reps = int(os.environ.get("WARM_REPS", "7"))
    workers = os.environ.get("PROBE_WORKERS")
    workers = int(workers) if workers else None

    all_rows = []

    # 1. Raw hash_only
    hrows = run_cmd(exe, "hash_only", threads, corpus, 5, "warm", workers=workers)
    all_rows.extend(hrows)
    h_med = statistics.median(r["wall_ms"] for r in hrows)
    h_cpu = statistics.median(r["cpu_ms"] for r in hrows)
    print(f"ab::Hash::update (838.8 MB): med wall = {h_med:.2f} ms ({EXPECTED_X4_LEN/h_med/1e6:.3f} GB/s), cpu = {h_cpu:.2f} ms\n")

    # 2. Fresh matrix (separate subprocess per rep, interleaved)
    modes = ["internal_ep", "public_ep", "internal_hash", "public_hash"]
    fresh_by_mode = {m: [] for m in modes}
    for i in range(fresh_reps):
        order = modes[i % len(modes):] + modes[:i % len(modes)]
        for m in order:
            r = run_cmd(exe, m, threads, corpus, 1, "fresh", workers=workers)[0]
            r["rep"] = i
            fresh_by_mode[m].append(r)
            all_rows.append(r)

    # 3. Warm matrix (separate subprocess per mode, 1 discarded warmup + warm_reps)
    warm_by_mode = {}
    for m in modes:
        rows = run_cmd(exe, m, threads, corpus, warm_reps, "warm", workers=workers)
        warm_by_mode[m] = rows
        all_rows.extend(rows)

    # 4. Staged public breakdown (fresh + warm)
    staged_modes = ["public_ep_staged", "public_hash_staged"]
    staged = {}
    for m in staged_modes:
        f_rows = []
        for i in range(fresh_reps):
            r = run_cmd(exe, m, threads, corpus, 1, "fresh", workers=workers)[0]
            r["rep"] = i
            f_rows.append(r)
            all_rows.append(r)
        w_rows = run_cmd(exe, m, threads, corpus, warm_reps, "warm", workers=workers)
        all_rows.extend(w_rows)
        staged[(m, "fresh")] = f_rows
        staged[(m, "warm")] = w_rows

    print(f"| mode | cond | n | med wall (ms) | min..max (ms) | GB/s | med cpu (ms) | med RSS (KiB) |")
    print(f"|---|---|---:|---:|---:|---:|---:|---:|")
    for cond, bucket in [("fresh", fresh_by_mode), ("warm", warm_by_mode)]:
        for m in modes:
            rs = bucket[m]
            ws = [r["wall_ms"] for r in rs]
            cs = [r["cpu_ms"] for r in rs]
            rss = [r["rss_kb"] for r in rs]
            med = statistics.median(ws)
            print(
                f"| `{m}` | {cond} | {len(rs)} | {med:.2f} | {min(ws):.2f}..{max(ws):.2f} | "
                f"{EXPECTED_X4_LEN/med/1e6:.3f} | {statistics.median(cs):.1f} | {statistics.median(rss):.0f} |"
            )

    print(f"\n### Pairwise gaps (median wall ms)")
    for cond, bucket in [("fresh", fresh_by_mode), ("warm", warm_by_mode)]:
        ie = statistics.median(r["wall_ms"] for r in bucket["internal_ep"])
        pe = statistics.median(r["wall_ms"] for r in bucket["public_ep"])
        ih = statistics.median(r["wall_ms"] for r in bucket["internal_hash"])
        ph = statistics.median(r["wall_ms"] for r in bucket["public_hash"])
        print(
            f"- {cond}: public_ep - internal_ep = **{pe - ie:+.2f} ms** ({pe/ie:.4f}x) | "
            f"internal_hash - internal_ep = **{ih - ie:+.2f} ms** ({ih/ie:.4f}x) | "
            f"public_hash - public_ep = **{ph - pe:+.2f} ms** ({ph/pe:.4f}x) | "
            f"public_hash - internal_ep = **{ph - ie:+.2f} ms** ({ph/ie:.4f}x)"
        )

    print(f"\n### Public adapter stage breakdown (median ms)")
    print(f"| mode | cond | wall | new | first | wait | sink | eof_stop |")
    print(f"|---|---|---:|---:|---:|---:|---:|---:|")
    for (m, cond), rs in staged.items():
        def med(k):
            return statistics.median(r[k] for r in rs)
        print(
            f"| `{m}` | {cond} | {med('wall_ms'):.2f} | {med('t_new_ms'):.2f} | "
            f"{med('t_first_ms'):.2f} | {med('t_wait_ms'):.2f} | {med('t_sink_ms'):.2f} | {med('t_eof_ms'):.2f} |"
        )

    print(f"\n### Internal deterministic counters (warm median)")
    for m in ["internal_ep", "internal_hash"]:
        rs = warm_by_mode[m]
        print(
            f"- `{m}`: main_decoded={statistics.median(r['main_decoded'] for r in rs):.0f}, "
            f"worker_decoded={statistics.median(r['worker_decoded'] for r in rs):.0f}, "
            f"pool_hits={statistics.median(r['pool_hits'] for r in rs):.0f}, "
            f"pool_misses={statistics.median(r['pool_misses'] for r in rs):.0f}, "
            f"small_blocks={statistics.median(r['small_blocks'] for r in rs):.0f}"
        )

    if out_jsonl:
        out_jsonl.parent.mkdir(parents=True, exist_ok=True)
        with out_jsonl.open("w") as f:
            for r in all_rows:
                f.write(json.dumps(r) + "\n")
        print(f"\nWrote {len(all_rows)} rows to {out_jsonl}")


if __name__ == "__main__":
    main()
