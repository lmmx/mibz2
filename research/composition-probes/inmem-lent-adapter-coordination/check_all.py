#!/usr/bin/env python3
"""Verify exact hashes, endpoints, block counts, and non-fallback across Wikidata x4 + held-out corpora."""
import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

CORPORA = [
    ("target/wikidata.bz2", True, "wikidata-x4", 838_800_784, 1_724, "0000000000042fc4", "0bb184f44d120804"),
    ("target/wikidata.bz2", False, "wikidata-x1", 209_700_196, 431, None, "a8830caee5c511a6"),
    ("research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", False, "text", 7_937_675, 8, None, None),
    ("research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", False, "runs", 2_500_444, 1, None, None),
    ("research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2", False, "pattern", 4_900_000, 6, None, None),
    ("research/pooled-division/corpora/records.bz2", False, "records", 2_400_000, 3, None, None),
    ("research/pooled-division/corpora/random.bz2", False, "random", 2_000_000, 3, None, None),
]


def run_one(exe, mode, threads, path, x4, reps=1, cond="fresh"):
    env = os.environ.copy()
    env["PROBE_X4"] = "1" if x4 else "0"
    env["PROBE_CONDITION"] = cond
    out = subprocess.check_output([str(exe), mode, str(threads), str(path), str(reps)], env=env, text=True)
    return [json.loads(l) for l in out.strip().splitlines() if l.strip()]


def main():
    base_exe = Path(sys.argv[1])
    cand_exe = Path(sys.argv[2])
    threads = int(sys.argv[3]) if len(sys.argv) > 3 else 4

    print(f"| corpus | mode | bytes | blocks | base hash | cand hash | match |")
    print(f"|---|---|---:|---:|---|---|---|")
    for path, x4, name, exp_len, exp_blk, exp_ends, exp_hash in CORPORA:
        if not Path(path).exists():
            print(f"SKIP missing {path}", file=sys.stderr)
            continue
        for mode in ("internal_hash", "public_hash"):
            rb = run_one(base_exe, mode, threads, path, x4)[0]
            rc = run_one(cand_exe, mode, threads, path, x4)[0]
            ok = (
                rb["bytes"] == exp_len
                and rc["bytes"] == exp_len
                and rb["blocks"] == exp_blk
                and rc["blocks"] == exp_blk
                and rb["hash"] == rc["hash"]
                and rb["ends"] == rc["ends"]
                and (exp_hash is None or rc["hash"] == exp_hash)
                and (exp_ends is None or rc["ends"] == exp_ends)
                and not rb["fallback"]
                and not rc["fallback"]
            )
            print(
                f"| `{name}` | `{mode}` | {rc['bytes']} | {rc['blocks']} | "
                f"`{rb['hash']}` | `{rc['hash']}` | {'PASS' if ok else 'FAIL'} |"
            )
            if not ok:
                print("MISMATCH:", rb, rc, file=sys.stderr)
                sys.exit(1)

    print("\n### Matched CPU comparison on held-out corpora (warm, 5 reps, internal_ep vs public_ep)")
    print("| corpus | base int cpu (ms) | cand int cpu (ms) | int ratio | base pub cpu (ms) | cand pub cpu (ms) | pub ratio |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for path, x4, name, *_ in CORPORA:
        if not Path(path).exists():
            continue
        reps = 5 if name in ("wikidata-x4", "wikidata-x1") else 11
        bi = statistics.median(r["cpu_ms"] for r in run_one(base_exe, "internal_ep", threads, path, x4, reps, "warm"))
        ci = statistics.median(r["cpu_ms"] for r in run_one(cand_exe, "internal_ep", threads, path, x4, reps, "warm"))
        bp = statistics.median(r["cpu_ms"] for r in run_one(base_exe, "public_ep", threads, path, x4, reps, "warm"))
        cp = statistics.median(r["cpu_ms"] for r in run_one(cand_exe, "public_ep", threads, path, x4, reps, "warm"))
        print(f"| `{name}` | {bi:.2f} | {ci:.2f} | {ci/bi:.4f}x | {bp:.2f} | {cp:.2f} | {cp/bp:.4f}x |")


if __name__ == "__main__":
    main()
