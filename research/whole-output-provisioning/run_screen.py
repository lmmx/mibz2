#!/usr/bin/env python3
"""Paired dual-build (default + JCC-32B) VM diagnostic runner for whole-output-provisioning.

Runs:
1. Exactness + malformed-input parity + MAP_HUGETLB probe (`--verify`).
2. `strace` syscall audit (`mremap` EFAULT / `madvise` counts) on A2_madv_hp & B1_worker_mpw.
3. Constrained-allocation (`RLIMIT_AS`) suite across all arms.
4. Shuffled interleaved fresh-subprocess paired rounds (n=5) for both `default` and `JCC-32B`
   builds across `wikidata-x4`, `text-x4`, and `random`, in both W=4 (saturated) and
   W=2 (idle-core overlap) regimes.
"""

from __future__ import annotations

import json
import math
import os
import random
import re
import resource
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "data"

T_CRIT = {
    1: 12.7062047,
    2: 4.3026527,
    3: 3.1824463,
    4: 2.7764451,
    5: 2.5705818,
    6: 2.4469119,
    7: 2.3646243,
    8: 2.3060041,
    9: 2.2621572,
}


def paired_ratio_ci(cand: list[float], base: list[float]) -> dict:
    assert len(cand) == len(base) and len(cand) >= 2
    logs = [math.log(c / b) for c, b in zip(cand, base)]
    n = len(logs)
    mean = sum(logs) / n
    sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1))
    se = sd / math.sqrt(n)
    t = T_CRIT.get(n - 1, 1.96)
    return {
        "n": n,
        "gmean": round(math.exp(mean), 4),
        "ci_lo": round(math.exp(mean - t * se), 4),
        "ci_hi": round(math.exp(mean + t * se), 4),
        "wins": sum(1 for c, b in zip(cand, base) if c < b),
    }


def invoke(
    exe: Path,
    arm: str,
    corpus: str,
    corpus_path: Path,
    workers: int,
    helpers: int,
    calls: int = 1,
    rlimit_mib: int | None = None,
) -> tuple[int, list[dict], str]:
    env = os.environ.copy()
    if arm == "A1_hugetlb":
        env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
    else:
        env.pop("GLIBC_TUNABLES", None)

    def preexec() -> None:
        if rlimit_mib is not None:
            lim = rlimit_mib * 1024 * 1024
            resource.setrlimit(resource.RLIMIT_AS, (lim, lim))

    cmd = [
        str(exe),
        arm,
        corpus,
        str(corpus_path),
        str(workers),
        str(helpers),
        str(calls),
    ]
    proc = subprocess.run(
        cmd,
        env=env,
        capture_output=True,
        text=True,
        preexec_fn=preexec if rlimit_mib is not None else None,
    )
    rows = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if line.startswith("{"):
            rows.append(json.loads(line))
    return proc.returncode, rows, proc.stderr.strip()


def run_strace_audit(exe: Path, corpora: dict[str, Path]) -> dict:
    out = {}
    for arm in ("B0_direct", "A1_hugetlb", "A2_madv_hp", "B1_worker_mpw", "B2_async_mpw"):
        env = os.environ.copy()
        if arm == "A1_hugetlb":
            env["GLIBC_TUNABLES"] = "glibc.malloc.hugetlb=1"
        else:
            env.pop("GLIBC_TUNABLES", None)
        helpers = "2" if arm == "B2_async_mpw" else "0"
        cmd = [
            "strace",
            "-f",
            "-qq",
            "-e",
            "trace=mremap,madvise",
            str(exe),
            arm,
            "wikidata-x4",
            str(corpora["wikidata-x4"]),
            "4",
            helpers,
            "1",
        ]
        p = subprocess.run(cmd, env=env, capture_output=True, text=True)
        err = p.stderr
        mremap_ok = len(re.findall(r"mremap\([^)]*\)\s*=\s*0x", err))
        mremap_efault = len(re.findall(r"mremap\([^)]*\)\s*=\s*-1\s+EFAULT", err))
        madv_hp = len(re.findall(r"madvise\([^)]*MADV_HUGEPAGE\)\s*=\s*0", err))
        madv_mpw_ok = len(re.findall(r"madvise\([^)]*MADV_POPULATE_WRITE\)\s*=\s*0", err))
        madv_mpw_err = len(re.findall(r"madvise\([^)]*MADV_POPULATE_WRITE\)\s*=\s*-1", err))
        out[arm] = {
            "rc": p.returncode,
            "mremap_ok": mremap_ok,
            "mremap_efault": mremap_efault,
            "madv_hugepage_ok": madv_hp,
            "madv_populate_write_ok": madv_mpw_ok,
            "madv_populate_write_err": madv_mpw_err,
        }
        print(f"STRACE {arm}: {out[arm]}", flush=True)
    return out


def run_rlimit_suite(exe: Path, corpora: dict[str, Path]) -> list[dict]:
    cases = [
        ("random", corpora["random"], 256),
        ("text", corpora["text"], 256),
        ("text-x8", corpora["text-x8"], 384),
        ("wikidata-x1", corpora["wikidata-x1"], 680),
    ]
    arms = [
        ("B0_direct", 4, 0),
        ("A1_hugetlb", 4, 0),
        ("A2_madv_hp", 4, 0),
        ("B1_worker_mpw", 4, 0),
        ("B2_async_mpw", 4, 2),
        ("B3_async_touch", 4, 2),
        ("B4_sync_par_mpw", 4, 0),
        ("C1_reuse_buf", 4, 0),
    ]
    results = []
    for cname, cpath, lim_mib in cases:
        want_hash = None
        for arm, w, h in arms:
            rc, rows, stderr = invoke(exe, arm, cname, cpath, w, h, calls=1, rlimit_mib=lim_mib)
            ok = rc == 0 and len(rows) == 1
            if ok:
                row = rows[0]
                if want_hash is None:
                    want_hash = row["out_hash"]
                else:
                    assert row["out_hash"] == want_hash, f"RLIMIT hash mismatch {cname} {arm}"
                rec = {
                    "corpus": cname,
                    "rlimit_mib": lim_mib,
                    "arm": arm,
                    "status": "PASS",
                    "vm_peak_mib": round(row["vm_peak_kib"] / 1024.0, 1),
                    "vm_hwm_mib": round(row["vm_hwm_kib"] / 1024.0, 1),
                    "minflt": row["minflt"],
                }
            else:
                rec = {
                    "corpus": cname,
                    "rlimit_mib": lim_mib,
                    "arm": arm,
                    "status": f"FAIL(rc={rc})",
                    "stderr": stderr[:160],
                }
            results.append(rec)
            print(f"RLIMIT {cname} ({lim_mib} MiB) {arm}: {rec['status']} peak={rec.get('vm_peak_mib')}", flush=True)
    return results


def main() -> None:
    DATA.mkdir(parents=True, exist_ok=True)
    exe_default = Path("/tmp/wop-target-default/release/examples/wop_probe")
    exe_jcc32 = Path("/tmp/wop-target-jcc32/release/examples/wop_probe")
    corpora_dir = Path("/tmp/wop-corpora")
    corpora = {
        "wikidata-x4": corpora_dir / "wikidata-x4.bz2",
        "wikidata-x1": corpora_dir / "wikidata.bz2",
        "text-x4": corpora_dir / "text-x4.bz2",
        "text-x8": corpora_dir / "text-x8.bz2",
        "text": corpora_dir / "text.bz2",
        "random": corpora_dir / "random.bz2",
    }

    # 1. Verify exactness, malformed parity, MAP_HUGETLB on both builds
    verify_log = {}
    for bname, exe in (("default", exe_default), ("jcc32", exe_jcc32)):
        p = subprocess.run(
            [
                str(exe),
                "--verify",
                str(corpora["random"]),
                str(corpora["text-x4"]),
                str(corpora["wikidata-x1"]),
            ],
            capture_output=True,
            text=True,
            check=True,
        )
        verify_log[bname] = p.stdout.strip().splitlines()
        print(f"=== VERIFY {bname} ===", flush=True)
        for line in verify_log[bname]:
            print(" ", line, flush=True)

    # 2. Strace audit (default build)
    print("=== STRACE AUDIT ===", flush=True)
    strace_audit = run_strace_audit(exe_default, corpora)

    # 3. RLIMIT_AS suite (default build)
    print("=== RLIMIT_AS SUITE ===", flush=True)
    rlimit_results = run_rlimit_suite(exe_default, corpora)

    # 4. Paired dual-build interleaved benchmark rounds (n=5)
    rounds = int(os.environ.get("WOP_ROUNDS", "5"))
    rng = random.Random(20261218)
    raw_rows: list[dict] = []
    raw_path = DATA / "vm_screen_raw.jsonl"

    w4_wikidata_arms = [
        ("B0_direct", 4, 0, 1),
        ("B0_fallback", 4, 0, 1),
        ("A1_hugetlb", 4, 0, 1),
        ("A2_madv_hp", 4, 0, 1),
        ("B1_worker_mpw", 4, 0, 1),
        ("B2_async_mpw", 4, 2, 1),
        ("B3_async_touch", 4, 2, 1),
        ("B4_sync_par_mpw", 4, 0, 1),
        ("C1_reuse_buf", 4, 0, 4),
        ("C2_reuse_vec_clear", 4, 0, 4),
    ]
    w4_guard_arms = [
        ("B0_direct", 4, 0, 1),
        ("A1_hugetlb", 4, 0, 1),
        ("A2_madv_hp", 4, 0, 1),
        ("B1_worker_mpw", 4, 0, 1),
        ("B2_async_mpw", 4, 2, 1),
        ("B3_async_touch", 4, 2, 1),
        ("B4_sync_par_mpw", 4, 0, 1),
        ("C1_reuse_buf", 4, 0, 4),
    ]
    w2_overlap_arms = [
        ("B0_direct", 2, 0, 1),
        ("B1_worker_mpw", 2, 0, 1),
        ("B2_async_mpw", 2, 2, 1),
        ("B3_async_touch", 2, 2, 1),
        ("B4_sync_par_mpw", 2, 0, 1),
    ]

    expected_hashes: dict[str, tuple[int, str]] = {}

    for bname, exe in (("default", exe_default), ("jcc32", exe_jcc32)):
        # Untimed warmup
        rc, rows, err = invoke(exe, "B0_direct", "wikidata-x1", corpora["wikidata-x1"], 4, 0, 1)
        assert rc == 0, f"warmup failed: {err}"

        plan = [
            ("W4", "wikidata-x4", w4_wikidata_arms),
            ("W2", "wikidata-x4", w2_overlap_arms),
            ("W4", "text-x4", w4_guard_arms),
            ("W4", "random", w4_guard_arms),
        ]
        for regime, cname, arm_list in plan:
            print(f"=== BENCH build={bname} regime={regime} corpus={cname} rounds={rounds} ===", flush=True)
            for r in range(rounds):
                order = list(arm_list)
                rng.shuffle(order)
                for arm, w, h, calls in order:
                    rc, rows, err = invoke(exe, arm, cname, corpora[cname], w, h, calls)
                    assert rc == 0 and len(rows) == calls, f"failed {bname} {regime} {cname} {arm}: rc={rc} err={err}"
                    for row in rows:
                        key = (row["out_len"], row["out_hash"])
                        if cname not in expected_hashes:
                            expected_hashes[cname] = key
                        else:
                            assert expected_hashes[cname] == key, f"HASH MISMATCH {cname} {arm}: {key} vs {expected_hashes[cname]}"
                        row["build"] = bname
                        row["regime"] = regime
                        row["round"] = r
                        raw_rows.append(row)
                print(f"  round {r + 1}/{rounds} done", flush=True)

    with raw_path.open("w") as f:
        for row in raw_rows:
            f.write(json.dumps(row) + "\n")

    # 5. Summarize
    summary: dict = {
        "verify": verify_log,
        "strace": strace_audit,
        "rlimit": rlimit_results,
        "expected_hashes": {k: {"len": v[0], "hash": v[1]} for k, v in expected_hashes.items()},
        "cells": {},
    }

    groups: dict[tuple[str, str, str], list[dict]] = {}
    for row in raw_rows:
        groups.setdefault((row["build"], row["regime"], row["corpus"]), []).append(row)

    for (bname, regime, cname), rows in sorted(groups.items()):
        cell_key = f"{bname}/{regime}/{cname}"
        # Group by arm_label (splitting Call 0 and Repeat for C1/C2)
        by_arm_round: dict[str, dict[int, list[dict]]] = {}
        for row in rows:
            arm = row["arm"]
            if arm in ("C1_reuse_buf", "C2_reuse_vec_clear"):
                label = f"{arm}:call0" if row["call"] == 0 else f"{arm}:repeat"
            else:
                label = arm
            by_arm_round.setdefault(label, {}).setdefault(row["round"], []).append(row)

        base_rounds = by_arm_round["B0_direct"]
        base_api = [base_rounds[r][0]["api_s"] for r in range(rounds)]
        base_wall = [base_rounds[r][0]["wall_s"] for r in range(rounds)]
        base_cpu = [base_rounds[r][0]["cpu_s"] for r in range(rounds)]

        cell_summary = {}
        for label, rdict in sorted(by_arm_round.items()):
            # Per-round representative value (median over repeat calls 1..3 for :repeat)
            per_round = []
            for r in range(rounds):
                rs = rdict[r]
                per_round.append(
                    {
                        "api_s": statistics.median(x["api_s"] for x in rs),
                        "wall_s": statistics.median(x["wall_s"] for x in rs),
                        "drop_s": statistics.median(x["drop_s"] for x in rs),
                        "user_s": statistics.median(x["user_s"] for x in rs),
                        "sys_s": statistics.median(x["sys_s"] for x in rs),
                        "cpu_s": statistics.median(x["cpu_s"] for x in rs),
                        "minflt": statistics.median(x["minflt"] for x in rs),
                        "vm_hwm_mib": statistics.median(x["vm_hwm_kib"] for x in rs) / 1024.0,
                        "vm_peak_mib": statistics.median(x["vm_peak_kib"] for x in rs) / 1024.0,
                        "anon_huge_mib": statistics.median(x["anon_huge_kib"] for x in rs) / 1024.0,
                    }
                )
            rec = {
                "api_ms_med": round(statistics.median(x["api_s"] for x in per_round) * 1000.0, 2),
                "wall_ms_med": round(statistics.median(x["wall_s"] for x in per_round) * 1000.0, 2),
                "drop_ms_med": round(statistics.median(x["drop_s"] for x in per_round) * 1000.0, 2),
                "user_ms_med": round(statistics.median(x["user_s"] for x in per_round) * 1000.0, 2),
                "sys_ms_med": round(statistics.median(x["sys_s"] for x in per_round) * 1000.0, 2),
                "cpu_ms_med": round(statistics.median(x["cpu_s"] for x in per_round) * 1000.0, 2),
                "minflt_med": int(round(statistics.median(x["minflt"] for x in per_round))),
                "vm_hwm_mib_med": round(statistics.median(x["vm_hwm_mib"] for x in per_round), 1),
                "vm_peak_mib_med": round(statistics.median(x["vm_peak_mib"] for x in per_round), 1),
                "anon_huge_mib_med": round(statistics.median(x["anon_huge_mib"] for x in per_round), 1),
            }
            if label != "B0_direct":
                rec["api_vs_b0"] = paired_ratio_ci([x["api_s"] for x in per_round], base_api)
                rec["wall_vs_b0"] = paired_ratio_ci([x["wall_s"] for x in per_round], base_wall)
                rec["cpu_vs_b0"] = paired_ratio_ci([x["cpu_s"] for x in per_round], base_cpu)
            cell_summary[label] = rec
        summary["cells"][cell_key] = cell_summary

    summary_path = DATA / "vm_screen_summary.json"
    summary_path.write_text(json.dumps(summary, indent=2) + "\n")
    print(f"Wrote {raw_path} and {summary_path}", flush=True)

    # Print readable tables
    for cell_key, csum in summary["cells"].items():
        print(f"\n--- {cell_key} ---")
        print(f"{'Arm':<24} {'API ms':>8} {'Wall ms':>8} {'Drop':>6} {'User':>7} {'Sys':>7} {'Minflt':>8} {'HWM':>6} {'Peak':>7} {'AHP':>6}  API vs B0")
        for label, d in csum.items():
            ci = ""
            if "api_vs_b0" in d:
                r = d["api_vs_b0"]
                ci = f"{r['gmean']:.4f} [{r['ci_lo']:.4f}, {r['ci_hi']:.4f}] ({r['wins']}/{r['n']})"
            print(
                f"{label:<24} {d['api_ms_med']:>8.2f} {d['wall_ms_med']:>8.2f} {d['drop_ms_med']:>6.1f} "
                f"{d['user_ms_med']:>7.1f} {d['sys_ms_med']:>7.1f} {d['minflt_med']:>8d} "
                f"{d['vm_hwm_mib_med']:>6.1f} {d['vm_peak_mib_med']:>7.1f} {d['anon_huge_mib_med']:>6.1f}  {ci}"
            )


if __name__ == "__main__":
    main()
