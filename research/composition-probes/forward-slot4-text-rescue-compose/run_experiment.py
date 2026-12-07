#!/usr/bin/env python3
"""Stage 1B (Callgrind) and Stage 2 (paired default + JCC-32B) harness for
decoder-composition--forward-slot4-text-rescue-compose."""

import argparse
import json
import math
import os
import re
import subprocess
import sys
import time
from pathlib import Path

# Two-sided Student-t 95% critical values by df
T_CRIT_95 = {
    1: 12.706204736432095,
    2: 4.302652729911275,
    3: 3.182446305284263,
    4: 2.7764451051977987,
    5: 2.5705818366147395,
    6: 2.4469118487916806,
    7: 2.3646242510102993,
    8: 2.3060041350333704,
    9: 2.2621571627409915,
    10: 2.2281388519649385,
    11: 2.200985160082949,
    12: 2.1788128296634177,
    14: 2.1447866879169273,
    15: 2.131449545559323,
    20: 2.0859634472658364,
}


def paired_log_stats(base_vals, cand_vals):
    assert len(base_vals) == len(cand_vals) and len(base_vals) >= 2
    n = len(base_vals)
    logs = [math.log(c / b) for b, c in zip(base_vals, cand_vals)]
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t_crit = T_CRIT_95.get(n - 1, 1.96)
    lo = math.exp(mean - t_crit * se)
    hi = math.exp(mean + t_crit * se)
    gm = math.exp(mean)
    wins = sum(1 for b, c in zip(base_vals, cand_vals) if c < b)
    losses = sum(1 for b, c in zip(base_vals, cand_vals) if c > b)
    return gm, lo, hi, wins, losses


def median(vals):
    s = sorted(vals)
    m = len(s)
    if m % 2 == 1:
        return s[m // 2]
    return 0.5 * (s[m // 2 - 1] + s[m // 2])


def run_callgrind(probe_bin: Path, corpora_dir: Path, out_dir: Path):
    out_dir.mkdir(parents=True, exist_ok=True)
    # Exactly 20 Callgrind runs (PROTOCOL.md §5 finite budget: <= 20 Callgrind runs)
    plan = [
        ("text", ["C0_ship", "C1_fwd_orig", "A1_inplace", "A2_inplace_cap", "R1_parity"]),
        ("runs", ["C0_ship", "C1_fwd_orig", "R1_parity"]),
        ("open_low_rn", ["C0_ship", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"]),
        ("open_mid_rn", ["C0_ship", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"]),
    ]
    total_runs = sum(len(arms) for _, arms in plan)
    assert total_runs <= 20, f"exceeds Callgrind budget: {total_runs}"

    rows = []
    idx = 0
    for corpus, arms in plan:
        bz2 = corpora_dir / f"{corpus}.bz2"
        for arm in arms:
            idx += 1
            cg_out = out_dir / f"cg_{corpus}_{arm}.out"
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--branch-sim=yes",
                "--LL=2097152,16,64",
                f"--callgrind-out-file={cg_out}",
                str(probe_bin),
                "callgrind",
                arm,
                str(bz2),
                "1",
            ]
            t0 = time.monotonic()
            print(f"[{idx}/{total_runs}] callgrind {corpus} {arm} ...", flush=True)
            proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
            dt = time.monotonic() - t0
            events = []
            summary = []
            for line in cg_out.read_text().splitlines():
                if line.startswith("events:"):
                    events = line.split(":", 1)[1].strip().split()
                elif line.startswith("summary:"):
                    summary = [int(x) for x in line.split(":", 1)[1].strip().split()]
            kv = dict(zip(events, summary))
            row = {
                "corpus": corpus,
                "arm": arm,
                "wall_s": round(dt, 2),
                "Ir": kv.get("Ir", 0),
                "Dr": kv.get("Dr", 0),
                "Dw": kv.get("Dw", 0),
                "I1mr": kv.get("I1mr", 0),
                "D1mr": kv.get("D1mr", 0),
                "D1mw": kv.get("D1mw", 0),
                "ILmr": kv.get("ILmr", 0),
                "DLmr": kv.get("DLmr", 0),
                "DLmw": kv.get("DLmw", 0),
                "Bc": kv.get("Bc", 0),
                "Bcm": kv.get("Bcm", 0),
                "Bi": kv.get("Bi", 0),
                "Bim": kv.get("Bim", 0),
            }
            rows.append(row)
            print(
                f"  done in {dt:.1f}s: Ir={row['Ir']:,} Dw={row['Dw']:,} DLmr={row['DLmr']:,} "
                f"DLmw={row['DLmw']:,} Bcm={row['Bcm']:,} Bi={row['Bi']:,}",
                flush=True,
            )

    tsv_path = out_dir / "callgrind_summary.tsv"
    cols = ["corpus", "arm", "Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"]
    with tsv_path.open("w") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            f.write("\t".join(str(r[c]) for c in cols) + "\n")
    print(f"Wrote {tsv_path}", flush=True)


def run_bench(
    probe_bin: Path,
    build_label: str,
    corpora_dir: Path,
    out_dir: Path,
    rounds: int,
    only: list[str] | None = None,
    resume: bool = False,
):
    out_dir.mkdir(parents=True, exist_ok=True)
    corpus_plan = [
        ("text", ["C0_ship", "C1_fwd_orig", "A1_inplace", "A2_inplace_cap", "R1_parity", "R2_parity_pat", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 1),
        ("runs", ["C0_ship", "C1_fwd_orig", "R1_parity", "R2_parity_pat", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 3),
        ("records", ["C0_ship", "C1_fwd_orig", "A1_inplace", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 1),
        ("random", ["C0_ship", "C1_fwd_orig", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 1),
        ("pattern", ["C0_ship", "C1_fwd_orig", "R1_parity", "R2_parity_pat", "V1_chunklong", "V2_packed32"], 3),
        ("onebyte", ["C0_ship", "C1_fwd_orig", "R1_parity", "R2_parity_pat", "V1_chunklong", "V2_packed32"], 3),
        ("open_low_rn", ["C0_ship", "C1_fwd_orig", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 2),
        ("open_mid_rn", ["C0_ship", "C1_fwd_orig", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 2),
        ("open_text_mix", ["C0_ship", "C1_fwd_orig", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 2),
        ("rle_dense_open", ["C0_ship", "C1_fwd_orig", "R1_parity", "V1_chunklong", "V2_packed32", "V3_cl_privoutq", "V4_p32_privoutq"], 2),
    ]
    modes = [
        ("1W_COLD64M", 1, 64, ["taskset", "-c", "0"]),
        ("1W_WARM", 1, 0, ["taskset", "-c", "0"]),
        ("2T_COLD64M", 2, 64, []),
    ]

    raw_path = out_dir / f"bench_{build_label}_raw.jsonl"
    summary_path = out_dir / f"bench_{build_label}_summary.tsv"

    # Load any existing complete (corpus, mode) cells when resuming
    existing: dict[tuple[str, str], dict[str, list[dict]]] = {}
    if resume and raw_path.exists():
        for line in raw_path.read_text().splitlines():
            line = line.strip()
            if not line:
                continue
            try:
                rec = json.loads(line)
            except json.JSONDecodeError:
                continue
            key = (rec["corpus"], rec["mode"])
            existing.setdefault(key, {}).setdefault(rec["arm"], []).append(rec)

    only_set = set(only) if only else None
    complete_records: dict[tuple[str, str], dict[str, list[dict]]] = {}

    for corpus, arms, base_rep in corpus_plan:
        bz2 = corpora_dir / f"{corpus}.bz2"
        for mode_name, threads, cold_mib, prefix in modes:
            key = (corpus, mode_name)
            prev = existing.get(key, {})
            if all(len(prev.get(a, [])) >= rounds for a in arms):
                complete_records[key] = {a: prev[a][:rounds] for a in arms}
                continue
            if only_set is not None and corpus not in only_set:
                continue
            repeats = base_rep if cold_mib == 0 else max(1, base_rep - 1)
            cell_recs = {a: [] for a in arms}
            t0 = time.monotonic()
            for r in range(rounds):
                shift = r % len(arms)
                order = arms[shift:] + arms[:shift]
                if r % 2 == 1:
                    order = list(reversed(order))
                for arm in order:
                    cmd = prefix + [
                        str(probe_bin),
                        "time",
                        arm,
                        str(bz2),
                        str(threads),
                        str(repeats),
                        str(cold_mib),
                    ]
                    proc = subprocess.run(cmd, capture_output=True, text=True, check=True)
                    rec = json.loads(proc.stdout.strip())
                    rec["build"] = build_label
                    rec["corpus"] = corpus
                    rec["mode"] = mode_name
                    rec["round"] = r
                    cell_recs[arm].append(rec)
            complete_records[key] = cell_recs
            # Append completed cell atomically to raw_path
            with raw_path.open("a") as rf:
                for r in range(rounds):
                    for arm in arms:
                        rf.write(json.dumps(cell_recs[arm][r]) + "\n")
                rf.flush()
            dt = time.monotonic() - t0
            print(f"[{build_label}] {corpus:15s} {mode_name:10s} ({len(arms)} arms x {rounds}r) in {dt:.1f}s", flush=True)

    # Rewrite clean deduplicated raw jsonl & summary tsv from all complete cells
    summary_rows = []
    with raw_path.open("w") as rf:
        for corpus, arms, _ in corpus_plan:
            for mode_name, _, _, _ in modes:
                key = (corpus, mode_name)
                if key not in complete_records:
                    continue
                cell_recs = complete_records[key]
                for r in range(rounds):
                    for arm in arms:
                        rf.write(json.dumps(cell_recs[arm][r]) + "\n")
                c0_w = [x["wall"] for x in cell_recs["C0_ship"]]
                c0_r = [x["rss_kib"] for x in cell_recs["C0_ship"]]
                r1_w = [x["wall"] for x in cell_recs["R1_parity"]]
                for arm in arms:
                    w = [x["wall"] for x in cell_recs[arm]]
                    rss = [x["rss_kib"] for x in cell_recs[arm]]
                    med_ms = median(w) * 1000.0
                    med_rss = median(rss)
                    if arm == "C0_ship":
                        gm0, lo0, hi0, w0, l0 = 1.0, 1.0, 1.0, 0, 0
                    else:
                        gm0, lo0, hi0, w0, l0 = paired_log_stats(c0_w, w)
                    if arm == "R1_parity":
                        gmr, lor, hir, wr, lr = 1.0, 1.0, 1.0, 0, 0
                    else:
                        gmr, lor, hir, wr, lr = paired_log_stats(r1_w, w)
                    rss_ratio = median([cr / br for br, cr in zip(c0_r, rss)])
                    summary_rows.append(
                        {
                            "build": build_label,
                            "corpus": corpus,
                            "mode": mode_name,
                            "arm": arm,
                            "med_ms": f"{med_ms:.3f}",
                            "vs_C0": f"{gm0:.4f}",
                            "vs_C0_lo": f"{lo0:.4f}",
                            "vs_C0_hi": f"{hi0:.4f}",
                            "vs_C0_wl": f"{w0}/{l0}",
                            "vs_R1": f"{gmr:.4f}",
                            "vs_R1_lo": f"{lor:.4f}",
                            "vs_R1_hi": f"{hir:.4f}",
                            "vs_R1_wl": f"{wr}/{lr}",
                            "med_rss_kib": f"{med_rss:.0f}",
                            "rss_vs_C0": f"{rss_ratio:.4f}",
                        }
                    )

    cols = [
        "build", "corpus", "mode", "arm", "med_ms",
        "vs_C0", "vs_C0_lo", "vs_C0_hi", "vs_C0_wl",
        "vs_R1", "vs_R1_lo", "vs_R1_hi", "vs_R1_wl",
        "med_rss_kib", "rss_vs_C0",
    ]
    with summary_path.open("w") as f:
        f.write("\t".join(cols) + "\n")
        for r in summary_rows:
            f.write("\t".join(r[c] for c in cols) + "\n")
    print(f"Wrote {summary_path} ({len(summary_rows)} rows)", flush=True)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--stage", choices=["callgrind", "bench"], required=True)
    ap.add_argument("--probe", type=Path, required=True)
    ap.add_argument("--corpora", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--build", default="default")
    ap.add_argument("--rounds", type=int, default=11)
    ap.add_argument("--only", nargs="*", default=None)
    ap.add_argument("--resume", action="store_true")
    args = ap.parse_args()
    if args.stage == "callgrind":
        run_callgrind(args.probe, args.corpora, args.out)
    else:
        run_bench(args.probe, args.build, args.corpora, args.out, args.rounds, args.only, args.resume)


if __name__ == "__main__":
    main()
