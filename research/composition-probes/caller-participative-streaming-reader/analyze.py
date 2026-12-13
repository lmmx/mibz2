"""Analyze primary Wikidata x4, secondary guard, and traced attribution TSVs."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
RES_DIR = PROBE_DIR / "results"


def load_tsv(path: Path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(xs):
    return statistics.median(xs) if xs else 0.0


def fmt_ratio(num_by_r, den_by_r):
    rs = sorted(set(num_by_r) & set(den_by_r))
    if not rs:
        return "n/a"
    ratios = [num_by_r[r] / den_by_r[r] for r in rs if den_by_r[r] > 0]
    if not ratios:
        return "n/a"
    wins = sum(1 for x in ratios if x < 1.0)
    return f"{med(ratios):.4f}x [{min(ratios):.4f}, {max(ratios):.4f}] ({wins}/{len(ratios)})"


def analyze_primary():
    path = RES_DIR / "primary_wikidata_x4.tsv"
    if not path.exists():
        print("missing primary_wikidata_x4.tsv")
        return
    rows = load_tsv(path)
    by_key = defaultdict(list)
    for r in rows:
        by_key[(r["kernel"], r["label"])].append(r)

    print("## 1. Primary Wikidata x4 (838.80 MB, 1,724 blocks) — Medians across n rounds")
    print(
        f"{'Kernel':4} {'Arm':16} {'OS_T':>4} {'Wall_ms':>9} {'CPU_ms':>9} {'Sys_ms':>7} {'RSS_MiB':>8} {'MinFlt':>8} {'C_Base':>6} {'C_Help':>6} {'C_Yld':>6} {'Wkrs':>6} {'Seams':>5}"
    )
    order = [
        "seq_1",
        "bz_w1_s4",
        "bz_w2_s8",
        "bz_w3_s12",
        "bz_w8_s32",
        "bz_w8_s16",
        "pool_t2",
        "pool_t3",
        "pool_t8",
        "cp_idle_t2_w4",
        "cp_base_t2_w4",
        "cp_full_t1_w2",
        "cp_full_t2_w4",
        "cp_staged_t2_w4",
        "cp_idle_t3_w6",
        "cp_full_t3_w6",
        "cp_staged_t3_w6",
        "cp_idle_t8_w16",
        "cp_full_t8_w16",
        "cp_full_t8_w32",
        "cp_staged_t8_w16",
    ]
    for kernel in ["S", "FT"]:
        for lbl in order:
            rs = by_key.get((kernel, lbl))
            if not rs:
                continue
            route = rs[0]["route"]
            t = int(rs[0]["threads"])
            os_t = 1 if route == "seq" else (t + 3 if route == "bz" else t)
            c_help = med([float(x["caller_full"]) + float(x["caller_stg_done"]) for x in rs])
            print(
                f"{kernel:4} {lbl:16} {os_t:4d} "
                f"{med([float(x['wall_ms']) for x in rs]):9.2f} "
                f"{med([float(x['cpu_ms']) for x in rs]):9.2f} "
                f"{med([float(x['stime_ms']) for x in rs]):7.2f} "
                f"{med([float(x['maxrss_kib']) for x in rs]) / 1024.0:8.2f} "
                f"{med([float(x['minflt']) for x in rs]):8.0f} "
                f"{med([float(x['caller_base']) for x in rs]):6.0f} "
                f"{c_help:6.0f} "
                f"{med([float(x['caller_yield']) for x in rs]):6.0f} "
                f"{med([float(x['workers']) for x in rs]):6.0f} "
                f"{med([float(x['seams']) for x in rs]):5.0f}"
            )

    def map_col(kernel, lbl, col):
        return {int(x["round"]): float(x[col]) for x in by_key[(kernel, lbl)]}

    print("\n## 2. Paired Ratios (Gate A: Caller-Helping vs pooled.rs & CP-Idle at matched OS threads)")
    for kernel in ["S", "FT"]:
        for (a, b) in [
            ("cp_full_t2_w4", "pool_t2"),
            ("cp_staged_t2_w4", "pool_t2"),
            ("cp_full_t2_w4", "cp_idle_t2_w4"),
            ("cp_staged_t2_w4", "cp_idle_t2_w4"),
            ("cp_base_t2_w4", "cp_idle_t2_w4"),
            ("cp_full_t3_w6", "pool_t3"),
            ("cp_staged_t3_w6", "pool_t3"),
            ("cp_full_t8_w16", "pool_t8"),
            ("cp_staged_t8_w16", "pool_t8"),
        ]:
            if (kernel, a) in by_key and (kernel, b) in by_key:
                rw = fmt_ratio(map_col(kernel, a, "wall_ms"), map_col(kernel, b, "wall_ms"))
                rc = fmt_ratio(map_col(kernel, a, "cpu_ms"), map_col(kernel, b, "cpu_ms"))
                rr = fmt_ratio(map_col(kernel, a, "maxrss_kib"), map_col(kernel, b, "maxrss_kib"))
                print(f"  [{kernel:2}] {a:16} / {b:14} | wall={rw} | cpu={rc} | rss={rr}")

    print("\n## 3. Paired Ratios (Gate B: CP vs BzReader & FT/S wall-vs-CPU transfer)")
    for kernel in ["S", "FT"]:
        for (a, b) in [
            ("cp_full_t2_w4", "bz_w2_s8"),
            ("cp_staged_t2_w4", "bz_w2_s8"),
            ("cp_full_t3_w6", "bz_w3_s12"),
            ("cp_full_t8_w16", "bz_w8_s32"),
            ("cp_staged_t8_w16", "bz_w8_s32"),
            ("cp_full_t8_w16", "bz_w8_s16"),
            ("cp_full_t1_w2", "seq_1"),
        ]:
            if (kernel, a) in by_key and (kernel, b) in by_key:
                rw = fmt_ratio(map_col(kernel, a, "wall_ms"), map_col(kernel, b, "wall_ms"))
                rc = fmt_ratio(map_col(kernel, a, "cpu_ms"), map_col(kernel, b, "cpu_ms"))
                rsys = fmt_ratio(map_col(kernel, a, "stime_ms"), map_col(kernel, b, "stime_ms"))
                rr = fmt_ratio(map_col(kernel, a, "maxrss_kib"), map_col(kernel, b, "maxrss_kib"))
                print(f"  [{kernel:2}] {a:16} / {b:12} | wall={rw} | cpu={rc} | sys={rsys} | rss={rr}")

    print("\n## 4. FT / S Transfer by Architecture (Wall vs CPU)")
    for lbl in [
        "seq_1",
        "bz_w2_s8",
        "bz_w3_s12",
        "bz_w8_s32",
        "pool_t2",
        "pool_t3",
        "pool_t8",
        "cp_full_t2_w4",
        "cp_staged_t2_w4",
        "cp_full_t3_w6",
        "cp_full_t8_w16",
        "cp_staged_t8_w16",
    ]:
        if ("FT", lbl) in by_key and ("S", lbl) in by_key:
            rw = fmt_ratio(map_col("FT", lbl, "wall_ms"), map_col("S", lbl, "wall_ms"))
            rc = fmt_ratio(map_col("FT", lbl, "cpu_ms"), map_col("S", lbl, "cpu_ms"))
            print(f"  FT/S {lbl:16} | wall={rw} | cpu={rc}")

    print("\n## 5. Gate C: CP-StagedHelp / CP-FullHelp")
    for kernel in ["S", "FT"]:
        for (a, b) in [
            ("cp_staged_t2_w4", "cp_full_t2_w4"),
            ("cp_staged_t3_w6", "cp_full_t3_w6"),
            ("cp_staged_t8_w16", "cp_full_t8_w16"),
        ]:
            if (kernel, a) in by_key and (kernel, b) in by_key:
                rw = fmt_ratio(map_col(kernel, a, "wall_ms"), map_col(kernel, b, "wall_ms"))
                rc = fmt_ratio(map_col(kernel, a, "cpu_ms"), map_col(kernel, b, "cpu_ms"))
                print(f"  [{kernel:2}] {a:16} / {b:14} | wall={rw} | cpu={rc}")


def analyze_guards():
    path = RES_DIR / "guards.tsv"
    if not path.exists():
        return
    rows = load_tsv(path)
    by_key = defaultdict(list)
    for r in rows:
        by_key[(r["corpus"], r["label"])].append(r)

    print("\n## 6. Secondary Guard Corpora (Stock S, median wall_ms / cpu_ms / RSS_MiB)")
    for corpus in sorted({r["corpus"] for r in rows}):
        print(f"### {corpus}")
        for lbl in [
            "seq_1",
            "bz_w2_s8",
            "pool_t2",
            "cp_idle_t2_w4",
            "cp_full_t2_w4",
            "cp_staged_t2_w4",
            "bz_w3_s12",
            "pool_t3",
            "cp_full_t3_w6",
            "cp_staged_t3_w6",
        ]:
            rs = by_key.get((corpus, lbl))
            if not rs:
                continue
            print(
                f"  {lbl:16} wall={med([float(x['wall_ms']) for x in rs]):7.2f}ms "
                f"cpu={med([float(x['cpu_ms']) for x in rs]):7.2f}ms "
                f"sys={med([float(x['stime_ms']) for x in rs]):5.2f}ms "
                f"rss={med([float(x['maxrss_kib']) for x in rs]) / 1024.0:6.2f}MiB"
            )


def analyze_traced():
    path = RES_DIR / "traced_attribution.tsv"
    if not path.exists():
        return
    rows = load_tsv(path)
    by_key = defaultdict(list)
    for r in rows:
        by_key[(r["kernel"], r["label"])].append(r)

    print("\n## 7. Traced Per-Thread Attribution & Inter-Block Delivery Wait (Medians, Wikidata x4)")
    print(
        f"{'K':2} {'Arm':16} {'Wall':>7} {'C_Exec':>7} {'C_Dly':>7} {'Sc_Exec':>7} {'Sc_Dly':>7} {'W_Exec':>8} {'W_Dly':>7} {'Find':>5} {'Wait':>6} {'Yld':>4} {'p50u':>6} {'p95u':>7} {'p99u':>7} {'maxu':>8}"
    )
    for (kernel, lbl), rs in sorted(by_key.items()):
        print(
            f"{kernel:2} {lbl:16} "
            f"{med([float(x['wall_ms']) for x in rs]):7.1f} "
            f"{med([float(x['caller_exec_ms']) for x in rs]):7.1f} "
            f"{med([float(x['caller_delay_ms']) for x in rs]):7.1f} "
            f"{med([float(x['scanner_exec_ms']) for x in rs]):7.1f} "
            f"{med([float(x['scanner_delay_ms']) for x in rs]):7.1f} "
            f"{med([float(x['worker_exec_sum_ms']) for x in rs]):8.1f} "
            f"{med([float(x['worker_delay_sum_ms']) for x in rs]):7.1f} "
            f"{med([float(x['finder_ms']) for x in rs]):5.1f} "
            f"{med([float(x['wait_ms']) for x in rs]):6.1f} "
            f"{med([float(x['caller_yield']) for x in rs]):4.0f} "
            f"{med([float(x['deliv_p50_us']) for x in rs]):6.1f} "
            f"{med([float(x['deliv_p95_us']) for x in rs]):7.1f} "
            f"{med([float(x['deliv_p99_us']) for x in rs]):7.1f} "
            f"{med([float(x['deliv_max_us']) for x in rs]):8.1f}"
        )


if __name__ == "__main__":
    analyze_primary()
    analyze_guards()
    analyze_traced()
