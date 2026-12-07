#!/usr/bin/env python3
"""Paired wall + steal-free CPU + VmHWM + Callgrind runner for
decoder-composition--zero-handover-high-concurrency-pipeline.

Distinguishes elapsed wall time from steal-free CPU time per PERFORMANCE-POLICY.md §2c,
computes paired per-round candidate/baseline medians, bootstrap 95% CIs (fixed seed),
win counts, and IQR/median validity (VALID if <= 0.10).
"""
from __future__ import annotations

import argparse
import os
import random
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


def bootstrap_ci(ratios: list[float], seed: int = 20261203, reps: int = 10000) -> tuple[float, float, float]:
    n = len(ratios)
    med = statistics.median(ratios)
    if n <= 1:
        return med, med, med
    rng = random.Random(seed)
    boots = sorted(statistics.median(ratios[rng.randrange(n)] for _ in range(n)) for _ in range(reps))
    lo = boots[int(0.025 * reps)]
    hi = boots[int(0.975 * reps)]
    return med, lo, hi


def iqr_over_med(vals: list[float]) -> float:
    if len(vals) < 4:
        return 0.0
    s = sorted(vals)
    q1 = s[len(s) // 4]
    q3 = s[(3 * len(s)) // 4]
    med = statistics.median(s)
    return (q3 - q1) / med if med > 0 else 0.0


def summarize_paired(raw_lines: list[str], baseline: str) -> list[str]:
    # RUN corpus arm threads round step wall_ns cpu_ns proc_ticks spawned peak_slots peak_ready_kib worker_heap_kib
    by_key: dict[tuple[str, int, str], dict[int, tuple[float, float, float]]] = defaultdict(dict)
    meta: dict[tuple[str, int, str], tuple[int, int, int, int]] = {}
    for line in raw_lines:
        p = line.split("\t")
        if p[0] != "RUN":
            continue
        corpus, arm, t, rnd = p[1], p[2], int(p[3]), int(p[4])
        wall_ms = int(p[6]) / 1e6
        cpu_ms = int(p[7]) / 1e6
        proc_ms = int(p[8]) * 10.0  # 100 Hz Linux USER_HZ -> 10 ms/tick
        by_key[(corpus, t, arm)][rnd] = (wall_ms, cpu_ms, proc_ms)
        meta[(corpus, t, arm)] = (int(p[9]), int(p[10]), int(p[11]), int(p[12]))

    out = []
    out.append(
        "corpus\tt\tarm\tvs_base\twall_med_ms\twall_ratio\twall_ci95\twall_wins\twall_iqr\tcpu_med_ms\tcpu_ratio\tcpu_ci95\tcpu_wins\tcpu_iqr\tspawned\tpeak_slots\tready_kib\twheap_kib"
    )
    groups = sorted({(c, t) for (c, t, _) in by_key})
    for corpus, t in groups:
        arms = sorted({a for (c, tt, a) in by_key if c == corpus and tt == t})
        base_map = by_key.get((corpus, t, baseline), {})
        for arm in arms:
            amap = by_key[(corpus, t, arm)]
            rnds = sorted(amap.keys())
            walls = [amap[r][0] for r in rnds]
            cpus = [amap[r][1] for r in rnds]
            w_med = statistics.median(walls)
            c_med = statistics.median(cpus)
            w_iqr = iqr_over_med(walls)
            c_iqr = iqr_over_med(cpus)
            sp, ps, rk, wh = meta[(corpus, t, arm)]
            if arm == baseline or not base_map:
                out.append(
                    f"{corpus}\t{t}\t{arm}\t{baseline}\t{w_med:.3f}\t1.0000\t[1.0000,1.0000]\t-\t{w_iqr:.4f}\t{c_med:.3f}\t1.0000\t[1.0000,1.0000]\t-\t{c_iqr:.4f}\t{sp}\t{ps}\t{rk}\t{wh}"
                )
            else:
                common = [r for r in rnds if r in base_map]
                w_ratios = [amap[r][0] / base_map[r][0] for r in common if base_map[r][0] > 0]
                c_ratios = [amap[r][1] / base_map[r][1] for r in common if base_map[r][1] > 0]
                wr, wlo, whi = bootstrap_ci(w_ratios, seed=hash((corpus, t, arm, "w")) & 0xFFFFFFFF)
                cr, clo, chi = bootstrap_ci(c_ratios, seed=hash((corpus, t, arm, "c")) & 0xFFFFFFFF)
                ww = sum(1 for x in w_ratios if x < 1.0)
                cw = sum(1 for x in c_ratios if x < 1.0)
                out.append(
                    f"{corpus}\t{t}\t{arm}\t{baseline}\t{w_med:.3f}\t{wr:.4f}\t[{wlo:.4f},{whi:.4f}]\t{ww}/{len(w_ratios)}\t{w_iqr:.4f}\t{c_med:.3f}\t{cr:.4f}\t[{clo:.4f},{chi:.4f}]\t{cw}/{len(c_ratios)}\t{c_iqr:.4f}\t{sp}\t{ps}\t{rk}\t{wh}"
                )
    return out


def run_cmd(cmd: list[str], pin_cpu0: bool = False) -> str:
    if pin_cpu0:
        cmd = ["taskset", "-c", "0"] + cmd
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    return res.stdout


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--data-dir", required=True)
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--tag", required=True)
    ap.add_argument("--mode", choices=["anatomy", "bench1t", "guards", "par2", "rss", "callgrind"], required=True)
    ap.add_argument("--cold", type=int, default=1)
    ap.add_argument("--rounds", type=int, default=7)
    args = ap.parse_args()

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    corp = Path(args.data_dir) / "corpora"
    reg = Path(args.data_dir) / "regime"

    if args.mode == "anatomy":
        lines = []
        for name, path in [
            ("wikidata", corp / "wikidata.bz2"),
            ("text", corp / "text.bz2"),
            ("records", corp / "records.bz2"),
            ("random", corp / "random.bz2"),
            ("runs", corp / "runs.bz2"),
            ("pattern", corp / "pattern.bz2"),
            ("onebyte", corp / "onebyte.bz2"),
            ("keyed_r08", reg / "keyed_r08.bz2"),
            ("keyed_r13", reg / "keyed_r13.bz2"),
            ("open_low_rn", reg / "open_low_rn.bz2"),
            ("open_mid_rn", reg / "open_mid_rn.bz2"),
        ]:
            out = run_cmd([args.bin, "--mode", "anatomy", "--file", str(path)], pin_cpu0=True)
            lines.append(f"# {name}")
            lines.extend(out.strip().splitlines())
        (out_dir / f"{args.tag}_anatomy.tsv").write_text("\n".join(lines) + "\n")
        print("\n".join(lines))

    elif args.mode == "bench1t":
        arms = "ship,ship_open_1t,da_bar_dual2inl,da_bar_inllong,m1_dual2inl,m1_inllong"
        raw_all: list[str] = []
        for name, path, rnds in [
            ("wikidata", corp / "wikidata.bz2", min(args.rounds, 7)),
            ("text", corp / "text.bz2", max(args.rounds, 9)),
            ("keyed_r08", reg / "keyed_r08.bz2", max(args.rounds, 9)),
            ("keyed_r13", reg / "keyed_r13.bz2", max(args.rounds, 9)),
            ("open_low_rn", reg / "open_low_rn.bz2", max(args.rounds, 9)),
            ("open_mid_rn", reg / "open_mid_rn.bz2", max(args.rounds, 9)),
        ]:
            out = run_cmd(
                [
                    args.bin,
                    "--mode",
                    "bench1t",
                    "--corpus",
                    name,
                    "--file",
                    str(path),
                    "--threads",
                    "1",
                    "--rounds",
                    str(rnds),
                    "--cold",
                    str(args.cold),
                    "--arms",
                    arms,
                ],
                pin_cpu0=True,
            )
            raw_all.extend(out.strip().splitlines())
        (out_dir / f"{args.tag}_bench1t_raw.tsv").write_text("\n".join(raw_all) + "\n")
        summary = summarize_paired(raw_all, "da_bar_inllong")
        (out_dir / f"{args.tag}_bench1t_summary.tsv").write_text("\n".join(summary) + "\n")
        print("\n".join(summary))

    elif args.mode == "guards":
        arms_1t = "ship,da_bar_dual2inl,da_bar_inllong,m1_dual2inl,m1_inllong"
        raw_1t: list[str] = []
        for name, path in [
            ("records", corp / "records.bz2"),
            ("random", corp / "random.bz2"),
            ("runs", corp / "runs.bz2"),
            ("pattern", corp / "pattern.bz2"),
            ("onebyte", corp / "onebyte.bz2"),
            ("repo_docs_md", reg / "repo_docs_md.bz2"),
            ("repo_src_rs", reg / "repo_src_rs.bz2"),
        ]:
            out = run_cmd(
                [
                    args.bin,
                    "--mode",
                    "bench1t",
                    "--corpus",
                    name,
                    "--file",
                    str(path),
                    "--threads",
                    "1",
                    "--rounds",
                    str(max(args.rounds, 9)),
                    "--cold",
                    str(args.cold),
                    "--arms",
                    arms_1t,
                ],
                pin_cpu0=True,
            )
            raw_1t.extend(out.strip().splitlines())
        (out_dir / f"{args.tag}_guards1t_raw.tsv").write_text("\n".join(raw_1t) + "\n")
        s1 = summarize_paired(raw_1t, "da_bar_inllong")
        (out_dir / f"{args.tag}_guards1t_summary.tsv").write_text("\n".join(s1) + "\n")
        print("=== GUARDS 1T ===")
        print("\n".join(s1))

        # 8T small-guard thread-spawn test (specifically curing #2391 runs 1.061 / pattern 1.025 HARM!)
        arms_8t = "ship,da_ov_dual2inl,da_ov_inllong,v_pool_dual2inl,v_pool_inllong"
        raw_8t: list[str] = []
        for name, path in [
            ("runs", corp / "runs.bz2"),
            ("pattern", corp / "pattern.bz2"),
            ("onebyte", corp / "onebyte.bz2"),
            ("records", corp / "records.bz2"),
            ("random", corp / "random.bz2"),
        ]:
            out = run_cmd(
                [
                    args.bin,
                    "--mode",
                    "benchpar",
                    "--corpus",
                    name,
                    "--file",
                    str(path),
                    "--threads",
                    "8",
                    "--rounds",
                    str(max(args.rounds, 7)),
                    "--cold",
                    "0",
                    "--arms",
                    arms_8t,
                ],
                pin_cpu0=False,
            )
            raw_8t.extend(out.strip().splitlines())
        (out_dir / f"{args.tag}_guards8t_raw.tsv").write_text("\n".join(raw_8t) + "\n")
        s8 = summarize_paired(raw_8t, "da_ov_inllong")
        (out_dir / f"{args.tag}_guards8t_summary.tsv").write_text("\n".join(s8) + "\n")
        print("\n=== GUARDS 8T ===")
        print("\n".join(s8))

    elif args.mode == "par2":
        arms = "ship,da_ov_dual2inl,da_ov_inllong,v_pool_dual2inl,v_pool_inllong,v_reader_inllong"
        raw: list[str] = []
        for name, path, rnds in [
            ("wikidata", corp / "wikidata.bz2", min(args.rounds, 5)),
            ("text", corp / "text.bz2", max(args.rounds, 7)),
            ("records", corp / "records.bz2", max(args.rounds, 7)),
            ("random", corp / "random.bz2", max(args.rounds, 7)),
            ("keyed_r08", reg / "keyed_r08.bz2", max(args.rounds, 7)),
            ("keyed_r13", reg / "keyed_r13.bz2", max(args.rounds, 7)),
        ]:
            out = run_cmd(
                [
                    args.bin,
                    "--mode",
                    "benchpar",
                    "--corpus",
                    name,
                    "--file",
                    str(path),
                    "--threads",
                    "2",
                    "--rounds",
                    str(rnds),
                    "--cold",
                    str(args.cold),
                    "--arms",
                    arms,
                ],
                pin_cpu0=False,
            )
            raw.extend(out.strip().splitlines())
        (out_dir / f"{args.tag}_par2_raw.tsv").write_text("\n".join(raw) + "\n")
        summary = summarize_paired(raw, "da_ov_inllong")
        (out_dir / f"{args.tag}_par2_summary.tsv").write_text("\n".join(summary) + "\n")
        print("\n".join(summary))

    elif args.mode == "rss":
        # Fresh isolated process per (corpus, threads, arm) for exact uncontaminated VmHWM + pool residency!
        rows = ["corpus\tt\tarm\twall_ms\tvm_hwm_kib\tworkers\tpeak_slots\tpeak_ready_kib\tpeak_pool_kib\tworker_heap_kib"]
        for cname, path in [("wikidata", corp / "wikidata.bz2"), ("text", corp / "text.bz2")]:
            for t in [1, 4, 8, 10, 12]:
                arms = ["ship", "da_ov_inllong", "v_pool_inllong", "v_pool_inllong_cap8"]
                if t == 1:
                    arms = ["ship", "da_bar_inllong", "m1_inllong"]
                for arm in arms:
                    out = run_cmd(
                        [args.bin, "--mode", "rss", "--file", str(path), "--threads", str(t), "--arm", arm]
                    )
                    for line in out.strip().splitlines():
                        if line.startswith("RSS\t"):
                            p = line.split("\t")
                            kv = dict(x.split("=", 1) for x in p[3:])
                            rows.append(
                                f"{cname}\t{t}\t{arm}\t{kv['wall_ms']}\t{kv['vm_hwm_kib']}\t{kv['workers']}\t{kv['peak_slots']}\t{kv['peak_ready_kib']}\t{kv['peak_pool_kib']}\t{kv['worker_heap_kib']}"
                            )
        (out_dir / f"{args.tag}_rss.tsv").write_text("\n".join(rows) + "\n")
        print("\n".join(rows))

    elif args.mode == "callgrind":
        rows = ["corpus\tcache\tarm\tIr\tDr\tDw\tD1mr\tD1mw\tDLmr\tDLmw\tBc\tBcm"]
        for cname, path in [("text", corp / "text.bz2"), ("keyed_r13", reg / "keyed_r13.bz2"), ("open_mid_rn", reg / "open_mid_rn.bz2")]:
            for cache_label, ll_spec in [("L2_256K", "262144,8,64"), ("L3_2M", "2097152,16,64")]:
                for arm in ["ship", "ship_open_1t", "da_bar_inllong", "m1_inllong"]:
                    cg_file = out_dir / f"cg_{cname}_{cache_label}_{arm}.out"
                    cmd = [
                        "valgrind",
                        "--tool=callgrind",
                        f"--callgrind-out-file={cg_file}",
                        "--cache-sim=yes",
                        "--branch-sim=yes",
                        "--D1=32768,8,64",
                        f"--LL={ll_spec}",
                        args.bin,
                        "--mode",
                        "callgrind",
                        "--file",
                        str(path),
                        "--arm",
                        arm,
                    ]
                    subprocess.run(cmd, capture_output=True, text=True, check=True)
                    events = []
                    summary_vals = []
                    for line in cg_file.read_text().splitlines():
                        if line.startswith("events:"):
                            events = line.split()[1:]
                        elif line.startswith("summary:"):
                            summary_vals = [int(x) for x in line.split()[1:]]
                    cg_file.unlink(missing_ok=True)
                    ev = dict(zip(events, summary_vals))
                    rows.append(
                        "\t".join(
                            [
                                cname,
                                cache_label,
                                arm,
                                str(ev.get("Ir", 0)),
                                str(ev.get("Dr", 0)),
                                str(ev.get("Dw", 0)),
                                str(ev.get("D1mr", 0)),
                                str(ev.get("D1mw", 0)),
                                str(ev.get("DLmr", 0)),
                                str(ev.get("DLmw", 0)),
                                str(ev.get("Bc", 0)),
                                str(ev.get("Bcm", 0)),
                            ]
                        )
                    )
        (out_dir / f"{args.tag}_callgrind.tsv").write_text("\n".join(rows) + "\n")
        print("\n".join(rows))


if __name__ == "__main__":
    main()
