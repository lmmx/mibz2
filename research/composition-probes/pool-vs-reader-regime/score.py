"""Score regime_observations.tsv, window_observations.tsv, and trace_attribution.tsv."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

RES = Path(__file__).resolve().parent / "results"


def median(xs):
    """Return the median of a numeric sequence."""
    return statistics.median(xs)


def paired_stats(rows, key_fn, num_mode, den_mode, field):
    """Collect paired round ratios between two modes."""
    by_key = defaultdict(dict)
    for r in rows:
        by_key[(key_fn(r), int(r["round"]))][r["mode"]] = float(r[field])
    out = defaultdict(list)
    for (k, rnd), m in by_key.items():
        if num_mode in m and den_mode in m and m[den_mode] > 0:
            out[k].append(m[num_mode] / m[den_mode])
    return out


def score_regime():
    """Print absolute and paired summaries for the concurrency-regime grid."""
    p = RES / "regime_observations.tsv"
    if not p.exists():
        return
    rows = list(csv.DictReader(p.open(), delimiter="\t"))
    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]
    modes = ["S", "C", "F", "T", "FT"]

    print(
        "## 1. Regime Grid: Absolute Medians (Wall ms, Process CPU ms [2 passes ru], Timed Ticks, Peak RSS KiB)"
    )
    print(
        "| Route | Mode | Wall ms | Timed ticks (u+s) | ru_utime ms | ru_stime ms | Peak RSS KiB | minflt | ru_nvcsw | ru_nivcsw | Open | Tours | Max tape B |"
    )
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    summary_rows = []
    for route in routes:
        for mode in modes:
            sub = [r for r in rows if r["route"] == route and r["mode"] == mode]
            if not sub:
                continue
            w = median([float(r["wall_ms"]) for r in sub])
            ticks = median([int(r["utime_ticks"]) + int(r["stime_ticks"]) for r in sub])
            ut = median([float(r["ru_utime_ms"]) for r in sub])
            st = median([float(r["ru_stime_ms"]) for r in sub])
            rss = median([int(r["hwm_KiB"]) for r in sub])
            flt = median([int(r["minflt"]) for r in sub])
            nvc = median([int(r["ru_nvcsw"]) for r in sub])
            niv = median([int(r["ru_nivcsw"]) for r in sub])
            oc = int(sub[0]["open_calls"])
            tc = int(sub[0]["tours"])
            mt = max(int(r["max_tape_B"]) for r in sub)
            print(
                f"| {route} | {mode} | {w:.2f} | {ticks:.0f} | {ut:.1f} | {st:.1f} | {rss:.0f} | {flt:.0f} | {nvc:.0f} | {niv:.0f} | {oc} | {tc} | {mt} |"
            )
            summary_rows.append((route, mode, w, ticks, ut, st, rss, flt, nvc, niv, oc, tc, mt))

    print("\n## 2. Regime Grid: Paired Ratios vs Same-Binary Control C (and Stock S)")
    print(
        "| Route | C wall ms | S/C wall | F/C wall [min,max] | T/C wall [min,max] | FT/C wall [min,max] | F/C CPU | T/C CPU | FT/C CPU | F/C RSS | T/C RSS | FT/C RSS |"
    )
    print("|---|---:|---:|---|---|---|---:|---:|---:|---:|---:|---:|")
    for route in routes:
        c_rows = [r for r in rows if r["route"] == route and r["mode"] == "C"]
        if not c_rows:
            continue
        c_wall = median([float(r["wall_ms"]) for r in c_rows])

        def fmt_ratio(nm, field="wall_ms", show_range=False):
            by_rnd = defaultdict(dict)
            for r in rows:
                if r["route"] == route:
                    if field == "cpu_ms":
                        val = float(r["ru_utime_ms"]) + float(r["ru_stime_ms"])
                    else:
                        val = float(r[field])
                    by_rnd[int(r["round"])][r["mode"]] = val
            ratios = sorted(
                m[nm] / m["C"] for m in by_rnd.values() if nm in m and "C" in m and m["C"] > 0
            )
            if not ratios:
                return "-"
            med = median(ratios)
            if show_range:
                wins = sum(1 for x in ratios if x < 1.0)
                return f"{med:.4f} [{ratios[0]:.4f},{ratios[-1]:.4f}] ({wins}/{len(ratios)})"
            return f"{med:.4f}"

        print(
            f"| {route} | {c_wall:.2f} | {fmt_ratio('S')} | "
            f"{fmt_ratio('F', 'wall_ms', True)} | {fmt_ratio('T', 'wall_ms', True)} | {fmt_ratio('FT', 'wall_ms', True)} | "
            f"{fmt_ratio('F', 'cpu_ms')} | {fmt_ratio('T', 'cpu_ms')} | {fmt_ratio('FT', 'cpu_ms')} | "
            f"{fmt_ratio('F', 'hwm_KiB')} | {fmt_ratio('T', 'hwm_KiB')} | {fmt_ratio('FT', 'hwm_KiB')} |"
        )


def score_window():
    """Print paired summaries for the BzReader window/slots sweep."""
    p = RES / "window_observations.tsv"
    if not p.exists():
        return
    rows = list(csv.DictReader(p.open(), delimiter="\t"))
    print("\n## 3. BzReader Window/Slots Sweep (slots = 1*W, 2*W, 4*W)")
    print(
        "| Route | Slots | C wall ms | F/C wall | T/C wall | FT/C wall | C CPU ms | F/C CPU | T/C CPU | FT/C CPU | C RSS KiB | F RSS KiB | T RSS KiB | FT RSS KiB |"
    )
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    cfgs = sorted({(r["route"], int(r["slots"])) for r in rows})
    for route, slots in cfgs:
        sub = [r for r in rows if r["route"] == route and int(r["slots"]) == slots]
        c_sub = [r for r in sub if r["mode"] == "C"]
        c_wall = median([float(r["wall_ms"]) for r in c_sub])
        c_cpu = median([float(r["ru_utime_ms"]) + float(r["ru_stime_ms"]) for r in c_sub])

        def med_ratio(nm, field):
            by_rnd = defaultdict(dict)
            for r in sub:
                val = (
                    (float(r["ru_utime_ms"]) + float(r["ru_stime_ms"]))
                    if field == "cpu"
                    else float(r[field])
                )
                by_rnd[int(r["round"])][r["mode"]] = val
            ratios = [m[nm] / m["C"] for m in by_rnd.values() if nm in m and "C" in m]
            return median(ratios) if ratios else 0.0

        def med_rss(nm):
            xs = [int(r["hwm_KiB"]) for r in sub if r["mode"] == nm]
            return median(xs) if xs else 0

        print(
            f"| {route} | {slots} | {c_wall:.2f} | {med_ratio('F', 'wall_ms'):.4f} | {med_ratio('T', 'wall_ms'):.4f} | {med_ratio('FT', 'wall_ms'):.4f} | "
            f"{c_cpu:.1f} | {med_ratio('F', 'cpu'):.4f} | {med_ratio('T', 'cpu'):.4f} | {med_ratio('FT', 'cpu'):.4f} | "
            f"{med_rss('C'):.0f} | {med_rss('F'):.0f} | {med_rss('T'):.0f} | {med_rss('FT'):.0f} |"
        )


def score_trace():
    """Print per-thread schedstat and stage timing medians."""
    p = RES / "trace_attribution.tsv"
    if not p.exists():
        return
    rows = list(csv.DictReader(p.open(), delimiter="\t"))
    routes = ["seq", "bz_w1", "bz_w2", "bz_w3", "bz_w8", "pool_w1", "pool_w2", "pool_w3", "pool_w8"]
    modes = ["C", "F", "T", "FT"]
    print(
        "\n## 4. Per-Thread Nanosecond Attribution (Traced Diagnostic Build, Medians over 3 Rounds)"
    )
    print(
        "| Route | Mode | Wall ms | Main exec | Feed exec | Scan exec | Work exec | Total exec | Scan delay | Work delay | Scan work | Scan wait | Work dec | Work wait | Pool scan | Pool dec | Pool wait | W nvcsw | W nivcsw |"
    )
    print(
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|"
    )
    for route in routes:
        for mode in modes:
            sub = [r for r in rows if r["route"] == route and r["mode"] == mode]
            if not sub:
                continue

            def m(f):
                return median([float(r[f]) for r in sub])

            tot = (
                m("main_exec_ms") + m("feeder_exec_ms") + m("scanner_exec_ms") + m("worker_exec_ms")
            )
            print(
                f"| {route} | {mode} | {m('wall_ms'):.1f} | {m('main_exec_ms'):.1f} | {m('feeder_exec_ms'):.1f} | "
                f"{m('scanner_exec_ms'):.1f} | {m('worker_exec_ms'):.1f} | {tot:.1f} | "
                f"{m('scanner_delay_ms'):.1f} | {m('worker_delay_ms'):.1f} | "
                f"{m('scan_work_ms'):.1f} | {m('scan_wait_ms'):.1f} | {m('work_decode_ms'):.1f} | {m('work_wait_ms'):.1f} | "
                f"{m('pool_scan_ms'):.1f} | {m('pool_decode_ms'):.1f} | {m('pool_wait_ms'):.1f} | "
                f"{m('worker_nvcsw'):.0f} | {m('worker_nivcsw'):.0f} |"
            )


if __name__ == "__main__":
    score_regime()
    score_window()
    score_trace()
