"""Reproducible statistical analysis of regime, window, and per-thread attribution grids."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

RES = Path(__file__).resolve().parent / "results"


def load_tsv(name: str):
    """Load a TSV file from results/ into a list of dicts."""
    with (RES / name).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def main():
    """Print paired CPU, pool-vs-reader, window, and attribution summaries."""
    reg = load_tsv("regime_observations.tsv")
    win = load_tsv("window_observations.tsv")
    trc = load_tsv("trace_attribution.tsv")

    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]

    print(
        "=== A. PAIRED PROCESS CPU (ru_utime+ru_stime, 2 passes) vs BOTH C and S (5 balanced rounds) ==="
    )
    print(
        f"{'Route':<8} {'S/C':>7} {'F/C':>7} {'T/C':>7} {'FT/C':>7} {'FT/T':>7} {'Synergy':>8} | {'F/S':>7} {'T/S':>7} {'FT/S':>7} {'FT<S':>5} | {'FT/S_tks':>8} {'FT<S_t':>6}"
    )
    for rt in routes:
        by_r = defaultdict(dict)
        by_rt = defaultdict(dict)
        for r in reg:
            if r["route"] == rt:
                by_r[int(r["round"])][r["mode"]] = float(r["ru_utime_ms"]) + float(r["ru_stime_ms"])
                by_rt[int(r["round"])][r["mode"]] = int(r["utime_ticks"]) + int(r["stime_ticks"])

        def mr(a, b, d=by_r):
            xs = [m[a] / m[b] for m in d.values() if a in m and b in m]
            return statistics.median(xs), sum(1 for x in xs if x < 1.0), len(xs)

        sc, _, _ = mr("S", "C")
        fc, _, _ = mr("F", "C")
        tc, _, _ = mr("T", "C")
        ftc, _, _ = mr("FT", "C")
        ftt, _, _ = mr("FT", "T")
        syn = ftc / (fc * tc)
        fs, _, _ = mr("F", "S")
        ts, _, _ = mr("T", "S")
        fts, fts_w, n = mr("FT", "S")
        fts_tk, fts_tw, nt = mr("FT", "S", by_rt)
        print(
            f"{rt:<8} {sc:7.4f} {fc:7.4f} {tc:7.4f} {ftc:7.4f} {ftt:7.4f} {syn:8.4f} | "
            f"{fs:7.4f} {ts:7.4f} {fts:7.4f} {fts_w}/{n}   | {fts_tk:8.4f} {fts_tw}/{nt}"
        )

    print("\n=== B. BzReader vs Pooled at MATCHED W (medians over 5 rounds) ===")
    print(
        f"{'W':<4} {'Mode':<4} {'Bz_CPU':>8} {'Pl_CPU':>8} {'Bz/Pl':>7} | {'Bz_sys':>7} {'Pl_sys':>7} | {'Bz_RSS':>8} {'Pl_RSS':>8} {'dRSS':>8} | {'Bz_flt':>7} {'Pl_flt':>7}"
    )
    for w in [1, 2, 3, 8]:
        for mode in ["S", "C", "F", "T", "FT"]:
            bz = [r for r in reg if r["route"] == f"bz_w{w}" and r["mode"] == mode]
            pl = [r for r in reg if r["route"] == f"pool_w{w}" and r["mode"] == mode]
            bc = statistics.median([float(r["ru_utime_ms"]) + float(r["ru_stime_ms"]) for r in bz])
            pc = statistics.median([float(r["ru_utime_ms"]) + float(r["ru_stime_ms"]) for r in pl])
            bs = statistics.median([float(r["ru_stime_ms"]) for r in bz])
            ps = statistics.median([float(r["ru_stime_ms"]) for r in pl])
            br = statistics.median([int(r["hwm_KiB"]) for r in bz])
            pr = statistics.median([int(r["hwm_KiB"]) for r in pl])
            bf = statistics.median([int(r["minflt"]) for r in bz])
            pf = statistics.median([int(r["minflt"]) for r in pl])
            print(
                f"w{w:<3} {mode:<4} {bc:8.1f} {pc:8.1f} {bc / pc:7.4f} | "
                f"{bs:7.1f} {ps:7.1f} | {br:8.0f} {pr:8.0f} {br - pr:+8.0f} | {bf:7.0f} {pf:7.0f}"
            )

    print("\n=== C. WINDOW SWEEP EFFECT: slots=1*W vs 2*W vs 4*W (3 balanced rounds) ===")
    print(
        f"{'Route':<7} {'Mode':<4} {'CPU_1W':>8} {'CPU_2W':>8} {'CPU_4W':>8} {'1W/4W':>7} | {'RSS_1W':>8} {'RSS_2W':>8} {'RSS_4W':>8} {'1W/4W':>7} | {'Wall_1W':>8} {'Wall_2W':>8} {'Wall_4W':>8}"
    )
    for w in [2, 3, 8]:
        for mode in ["C", "F", "T", "FT"]:
            vals, rss, wall = {}, {}, {}
            for mult in [1, 2, 4]:
                sub = [
                    r
                    for r in win
                    if r["route"] == f"bz_w{w}"
                    and int(r["slots"]) == mult * w
                    and r["mode"] == mode
                ]
                vals[mult] = statistics.median(
                    [float(r["ru_utime_ms"]) + float(r["ru_stime_ms"]) for r in sub]
                )
                rss[mult] = statistics.median([int(r["hwm_KiB"]) for r in sub])
                wall[mult] = statistics.median([float(r["wall_ms"]) for r in sub])
            print(
                f"bz_w{w:<3} {mode:<4} {vals[1]:8.1f} {vals[2]:8.1f} {vals[4]:8.1f} {vals[1] / vals[4]:7.4f} | "
                f"{rss[1]:8.0f} {rss[2]:8.0f} {rss[4]:8.0f} {rss[1] / rss[4]:7.4f} | "
                f"{wall[1]:8.1f} {wall[2]:8.1f} {wall[4]:8.1f}"
            )

    print(
        "\n=== D. PER-THREAD ATTRIBUTION: Exact CPU Breakdown & Serial-Scanner Crossover W* (3 rounds) ==="
    )
    for rt in ["bz_w1", "bz_w2", "bz_w3", "bz_w8"]:
        print(f"--- {rt} ---")
        for mode in ["C", "F", "T", "FT"]:
            sub = [r for r in trc if r["route"] == rt and r["mode"] == mode]
            m = lambda k: statistics.median([float(r[k]) for r in sub])
            tot = (
                m("main_exec_ms") + m("feeder_exec_ms") + m("scanner_exec_ms") + m("worker_exec_ms")
            )
            scan_share = m("scanner_exec_ms") / tot * 100.0
            w_star = m("worker_exec_ms") / m("scanner_exec_ms")
            print(
                f"  {mode:<2}: main={m('main_exec_ms'):5.1f} feed={m('feeder_exec_ms'):4.1f} "
                f"scan={m('scanner_exec_ms'):5.1f} ({scan_share:4.1f}%) work={m('worker_exec_ms'):6.1f} tot={tot:6.1f} | "
                f"W*={w_star:.2f} | scan_delay={m('scanner_delay_ms'):6.1f} scan_work={m('scan_work_ms'):5.1f} work_wait={m('work_wait_ms'):6.1f}"
            )

    print("\n=== E. POOLED ATTRIBUTION: Exact CPU Breakdown (3 rounds) ===")
    for rt in ["pool_w1", "pool_w2", "pool_w3", "pool_w8"]:
        print(f"--- {rt} ---")
        for mode in ["C", "F", "T", "FT"]:
            sub = [r for r in trc if r["route"] == rt and r["mode"] == mode]
            m = lambda k: statistics.median([float(r[k]) for r in sub])
            tot = m("main_exec_ms") + m("worker_exec_ms")
            print(
                f"  {mode:<2}: main={m('main_exec_ms'):5.1f} work={m('worker_exec_ms'):6.1f} tot={tot:6.1f} | "
                f"work_delay={m('worker_delay_ms'):7.1f} pool_scan={m('pool_scan_ms'):5.1f} pool_dec={m('pool_decode_ms'):6.1f} pool_wait={m('pool_wait_ms'):5.1f}"
            )


if __name__ == "__main__":
    main()
