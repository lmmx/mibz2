"""Analyze Edge64 + CompactLongFlat screen, diag/census, and multi-route confirmation TSVs."""

import csv
import math
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def median(xs: list[float]) -> float:
    return statistics.median(xs)


def order_bounds(xs: list[float]) -> tuple[float, float]:
    s = sorted(xs)
    n = len(s)
    if n >= 7:
        return s[1], s[-2]
    return s[0], s[-1]


def analyze_timed(path: Path, control: str = "C") -> None:
    if not path.exists():
        print(f"MISSING {path}")
        return
    rows = list(csv.DictReader(path.open(encoding="utf-8"), delimiter="\t"))
    by_route_arm: dict[tuple[str, str], dict[int, dict]] = defaultdict(dict)
    routes: list[str] = []
    arms: list[str] = []
    for row in rows:
        rt = row["route"]
        arm = row["mode"]
        rd = int(row["round"])
        if rt not in routes:
            routes.append(rt)
        if arm not in arms:
            arms.append(arm)
        by_route_arm[(rt, arm)][rd] = row

    print(f"=== TIMED ANALYSIS: {path.name} ({len(rows)} obs) ===")
    for rt in routes:
        print(f"\n--- Route: {rt} ---")
        hdr = (
            f"{'Arm':8s} {'N':>2s} {'MedCPU(ms)':>10s} {'CPU/C':>8s} {'[lo,hi]':>17s} "
            f"{'Wins':>5s} {'CPU/U':>8s} {'MedWall':>8s} {'Wall/C':>8s} "
            f"{'HWM(MiB)':>8s} {'RSS/C':>7s} {'minflt':>7s} {'e64KiB':>7s} {'tourKiB':>8s} {'spKiB':>6s}"
        )
        print(hdr)
        c_map = by_route_arm.get((rt, control), {})
        u_map = by_route_arm.get((rt, "U"), {})
        for arm in arms:
            a_map = by_route_arm.get((rt, arm), {})
            if not a_map:
                continue
            cpus = [float(r["proc_cpu_ms"]) for r in a_map.values()]
            walls = [float(r["wall_ms"]) for r in a_map.values()]
            hwms = [int(r["hwm_kib"]) / 1024.0 for r in a_map.values()]
            flts = [int(r["minflt"]) for r in a_map.values()]
            e64k = max(int(r["peak_edges64_cap"]) for r in a_map.values()) // 1024
            tourk = max(int(r["peak_tour_cap"]) for r in a_map.values()) // 1024
            spk = max(int(r["peak_spelling_cap"]) for r in a_map.values()) // 1024

            common_c = sorted(set(a_map) & set(c_map))
            if common_c and arm != control:
                rc = [
                    float(a_map[rd]["proc_cpu_ms"]) / float(c_map[rd]["proc_cpu_ms"])
                    for rd in common_c
                ]
                rw = [
                    float(a_map[rd]["wall_ms"]) / float(c_map[rd]["wall_ms"])
                    for rd in common_c
                ]
                rr = [
                    int(a_map[rd]["hwm_kib"]) / int(c_map[rd]["hwm_kib"])
                    for rd in common_c
                ]
                lo, hi = order_bounds(rc)
                wins = sum(1 for x in rc if x < 1.0)
                cpu_c_s = f"{median(rc):8.4f}"
                ci_s = f"[{lo:.4f},{hi:.4f}]"
                wins_s = f"{wins}/{len(rc)}"
                wall_c_s = f"{median(rw):8.4f}"
                rss_c_s = f"{median(rr):7.4f}"
            else:
                cpu_c_s = f"{1.0:8.4f}"
                ci_s = f"{'---':>17s}"
                wins_s = "---"
                wall_c_s = f"{1.0:8.4f}"
                rss_c_s = f"{1.0:7.4f}"

            common_u = sorted(set(a_map) & set(u_map))
            if common_u and arm != "U":
                ru = [
                    float(a_map[rd]["proc_cpu_ms"]) / float(u_map[rd]["proc_cpu_ms"])
                    for rd in common_u
                ]
                cpu_u_s = f"{median(ru):8.4f}"
            elif arm == "U":
                cpu_u_s = f"{1.0:8.4f}"
            else:
                cpu_u_s = f"{'n/a':>8s}"

            print(
                f"{arm:8s} {len(a_map):2d} {median(cpus):10.2f} {cpu_c_s} {ci_s:>17s} "
                f"{wins_s:>5s} {cpu_u_s} {median(walls):8.1f} {wall_c_s} "
                f"{median(hwms):8.2f} {rss_c_s} {int(median(flts)):7d} {e64k:7d} {tourk:8d} {spk:6d}"
            )


def analyze_diag(path: Path) -> None:
    if not path.exists():
        print(f"MISSING {path}")
        return
    rows = list(csv.DictReader(path.open(encoding="utf-8"), delimiter="\t"))
    by_rt_arm: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for r in rows:
        by_rt_arm[(r["route"], r["mode"])].append(r)

    print(f"\n=== DIAG / STAGE / CENSUS ANALYSIS: {path.name} ({len(rows)} obs) ===")
    for (rt, arm), grp in sorted(by_rt_arm.items()):
        med = lambda k: median([float(r[k]) for r in grp])
        pass1 = (med("construct_ns") - med("induce_ns") - med("wire_ns")) / 1e6
        induce = med("induce_ns") / 1e6
        wire = med("wire_ns") / 1e6
        walk = med("walk_ns") / 1e6
        scan = med("scan_ns") / 1e6
        dec = med("decode_ns") / 1e6
        other = dec - (pass1 + induce + wire + walk)
        tot_cpu = med("proc_cpu_ms")
        main_run = med("main_run_ns") / 1e6
        s_run = med("scanner_run_ns") / 1e6
        w_run = med("worker_run_ns") / 1e6
        m_run = med("magic_run_ns") / 1e6
        v1 = int(med("v1"))
        v25 = int(med("v2_5"))
        v616 = int(med("v6_16"))
        vlong = int(med("vlong"))
        vtot = v1 + v25 + v616 + vlong
        b1 = int(med("b1"))
        b25 = int(med("b2_5"))
        b616 = int(med("b6_16"))
        blong = int(med("blong"))
        btot = b1 + b25 + b616 + blong
        print(
            f"{rt:7s} {arm:7s}: procCPU={tot_cpu:7.1f}ms mainRun={main_run:7.1f}ms | "
            f"Pass1={pass1:5.1f} Induce={induce:5.1f} Wire={wire:5.1f} Walk={walk:6.1f} "
            f"Other={other:5.1f} Scan={scan:5.1f} | "
            f"thr(scan={s_run:.1f} wrk={w_run:.1f} mag={m_run:.1f}) | "
            f"codes(max={int(med('max_codes'))},mean={med('sum_codes')/max(1,med('calls')):.1f}) "
            f"in6(max={int(med('max_inline6'))},mean={med('sum_inline6')/max(1,med('calls')):.1f}) "
            f"sp(max={int(med('max_spelling'))//1024}K,mean={med('sum_spelling')/max(1,med('calls'))/1024:.1f}K) "
            f"lrules={int(med('long_rules'))} sjoins={int(med('short_joins'))}"
        )
        if vtot > 0:
            print(
                f"   CENSUS visits={vtot:,}: "
                f"len1={v1:,} ({100*v1/vtot:.1f}%), "
                f"len2..5={v25:,} ({100*v25/vtot:.1f}%), "
                f"len6..16={v616:,} ({100*v616/vtot:.1f}%), "
                f"LONG={vlong:,} ({100*vlong/vtot:.1f}%) | "
                f"INLINE1..5={100*(v1+v25)/vtot:.2f}% ZERO_INLINE16={100*(v1+v25+vlong)/vtot:.2f}%"
            )
            print(
                f"   CENSUS bytes ={btot:,}: "
                f"len1={b1:,} ({100*b1/btot:.1f}%), "
                f"len2..5={b25:,} ({100*b25/btot:.1f}%), "
                f"len6..16={b616:,} ({100*b616/btot:.1f}%), "
                f"LONG={blong:,} ({100*blong/btot:.1f}%)"
            )


def main() -> None:
    if len(sys.argv) > 1:
        for arg in sys.argv[1:]:
            p = Path(arg)
            if "diag" in p.name:
                analyze_diag(p)
            else:
                analyze_timed(p)
    else:
        for name in ("stage1_screen_seq.tsv", "stage2_rescue_seq.tsv", "stage3_confirm.tsv", "stage3_bz_w8.tsv"):
            p = RESULTS / name
            if p.exists():
                analyze_timed(p)
        for name in ("diag_seq.tsv", "diag_multi.tsv"):
            p = RESULTS / name
            if p.exists():
                analyze_diag(p)


if __name__ == "__main__":
    main()
