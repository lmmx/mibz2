"""Analyze 2x2 Flat x Tour factorial timed grid and diagnostic stage/per-thread dissection."""

import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"
ROUTES = ("seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3")
ARMS = ("U", "C", "F", "T", "FT")


def paired_summary(vals: list[float]) -> tuple[float, float, float, int]:
    """Return median, [2nd, n-1] order statistics, and win count (< 1.0)."""
    s = sorted(vals)
    med = median(s)
    # Exact order statistics (2nd and n-1th for n>=5, else min/max)
    lo = s[1] if len(s) >= 5 else s[0]
    hi = s[-2] if len(s) >= 5 else s[-1]
    wins = sum(1 for v in s if v < 1.0)
    return med, lo, hi, wins


def analyze_timed() -> str:
    """Summarize the balanced timed 2x2 factorial observations table."""
    rows = list(csv.DictReader((RESULTS / "observations.tsv").open(), delimiter="\t"))
    by_rr = defaultdict(dict)
    for r in rows:
        key = (r["route"], int(r["round"]))
        by_rr[key][r["mode"]] = r

    out = []
    out.append(
        "## 1. Timed 2x2 Factorial Summary (Wikidata x4, paired medians & [2nd, n-1] order stats)"
    )
    out.append("")
    out.append(
        "| Route | C med ms | U/C wall | F/C wall (wins) | T/C wall (wins) | FT/C wall (wins) | FT/F | FT/T | Interaction I |"
    )
    out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")

    summary_rows = []
    for route in ROUTES:
        rounds = sorted(rnd for (rt, rnd) in by_rr if rt == route)
        c_ms = median([float(by_rr[(route, rnd)]["C"]["wall_ms"]) for rnd in rounds])
        ratios = {}
        for num, den in (("U", "C"), ("F", "C"), ("T", "C"), ("FT", "C"), ("FT", "F"), ("FT", "T")):
            vals = [
                float(by_rr[(route, rnd)][num]["wall_ms"])
                / float(by_rr[(route, rnd)][den]["wall_ms"])
                for rnd in rounds
            ]
            ratios[(num, den)] = paired_summary(vals)
        # Multiplicative interaction per round: (FT/C) / ((F/C)*(T/C)) = (FT * C) / (F * T)
        inter_vals = [
            (
                float(by_rr[(route, rnd)]["FT"]["wall_ms"])
                * float(by_rr[(route, rnd)]["C"]["wall_ms"])
            )
            / (
                float(by_rr[(route, rnd)]["F"]["wall_ms"])
                * float(by_rr[(route, rnd)]["T"]["wall_ms"])
            )
            for rnd in rounds
        ]
        inter_med, inter_lo, inter_hi, _ = paired_summary(inter_vals)
        n = len(rounds)
        uc = ratios[("U", "C")]
        fc = ratios[("F", "C")]
        tc = ratios[("T", "C")]
        ftc = ratios[("FT", "C")]
        ftf = ratios[("FT", "F")]
        ftt = ratios[("FT", "T")]
        out.append(
            f"| {route} | {c_ms:.1f} | {uc[0]:.4f} [{uc[1]:.4f},{uc[2]:.4f}] | "
            f"**{fc[0]:.4f}** [{fc[1]:.4f},{fc[2]:.4f}] ({fc[3]}/{n}) | "
            f"**{tc[0]:.4f}** [{tc[1]:.4f},{tc[2]:.4f}] ({tc[3]}/{n}) | "
            f"**{ftc[0]:.4f}** [{ftc[1]:.4f},{ftc[2]:.4f}] ({ftc[3]}/{n}) | "
            f"{ftf[0]:.4f} | {ftt[0]:.4f} | {inter_med:.4f} [{inter_lo:.4f},{inter_hi:.4f}] |"
        )
        summary_rows.append(
            (route, c_ms, uc, fc, tc, ftc, ftf, ftt, (inter_med, inter_lo, inter_hi))
        )

    out.append("")
    out.append("## 2. Process CPU, Peak RSS (VmHWM), Page Faults & Retained Capacity")
    out.append("")
    out.append(
        "| Route | C CPU ticks | F/C CPU | T/C CPU | FT/C CPU | C RSS MiB | F/C RSS | T/C RSS | FT/C RSS | C/F/T/FT minflt | Tour cap KiB | Spell cap KiB (C/F) | Edges cap KiB (C/F) |"
    )
    out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---|---|")
    for route in ROUTES:
        rounds = sorted(rnd for (rt, rnd) in by_rr if rt == route)
        c_cpu = median([float(by_rr[(route, rnd)]["C"]["cpu_ticks"]) for rnd in rounds])
        f_cpu = median(
            [
                float(by_rr[(route, rnd)]["F"]["cpu_ticks"])
                / float(by_rr[(route, rnd)]["C"]["cpu_ticks"])
                for rnd in rounds
            ]
        )
        t_cpu = median(
            [
                float(by_rr[(route, rnd)]["T"]["cpu_ticks"])
                / float(by_rr[(route, rnd)]["C"]["cpu_ticks"])
                for rnd in rounds
            ]
        )
        ft_cpu = median(
            [
                float(by_rr[(route, rnd)]["FT"]["cpu_ticks"])
                / float(by_rr[(route, rnd)]["C"]["cpu_ticks"])
                for rnd in rounds
            ]
        )

        c_rss = median([float(by_rr[(route, rnd)]["C"]["hwm_kib"]) for rnd in rounds]) / 1024.0
        f_rss = median(
            [
                float(by_rr[(route, rnd)]["F"]["hwm_kib"])
                / float(by_rr[(route, rnd)]["C"]["hwm_kib"])
                for rnd in rounds
            ]
        )
        t_rss = median(
            [
                float(by_rr[(route, rnd)]["T"]["hwm_kib"])
                / float(by_rr[(route, rnd)]["C"]["hwm_kib"])
                for rnd in rounds
            ]
        )
        ft_rss = median(
            [
                float(by_rr[(route, rnd)]["FT"]["hwm_kib"])
                / float(by_rr[(route, rnd)]["C"]["hwm_kib"])
                for rnd in rounds
            ]
        )

        mf = "/".join(
            str(int(median([int(by_rr[(route, rnd)][a]["minflt"]) for rnd in rounds])))
            for a in ("C", "F", "T", "FT")
        )
        tcap = max(int(by_rr[(route, rnd)]["T"]["peak_tour_cap"]) for rnd in rounds) / 1024.0
        sc_c = max(int(by_rr[(route, rnd)]["C"]["peak_spelling_cap"]) for rnd in rounds) / 1024.0
        sc_f = max(int(by_rr[(route, rnd)]["F"]["peak_spelling_cap"]) for rnd in rounds) / 1024.0
        ec_c = max(int(by_rr[(route, rnd)]["C"]["peak_edges_cap"]) for rnd in rounds) / 1024.0
        ec_f = max(int(by_rr[(route, rnd)]["F"]["peak_edges_cap"]) for rnd in rounds) / 1024.0

        out.append(
            f"| {route} | {c_cpu:.0f} | {f_cpu:.4f} | {t_cpu:.4f} | {ft_cpu:.4f} | "
            f"{c_rss:.1f} | {f_rss:.4f} | {t_rss:.4f} | {ft_rss:.4f} | {mf} | "
            f"{tcap:.0f} | {sc_c:.0f} / {sc_f:.0f} | {ec_c:.0f} / {ec_f:.0f} |"
        )

    return "\n".join(out)


def analyze_diag() -> str:
    """Summarize the diagnostic stage-level and per-thread schedstat dissection."""
    p = RESULTS / "diag.tsv"
    if not p.exists():
        return ""
    rows = list(csv.DictReader(p.open(), delimiter="\t"))
    grouped = defaultdict(list)
    for r in rows:
        grouped[(r["route"], r["mode"])].append(r)

    def med(route, mode, col):
        return median([float(r[col]) for r in grouped[(route, mode)]])

    out = []
    out.append("")
    out.append("## 3. Stage-by-Stage Dissection on `seq` (Wikidata x4, medians in ms)")
    out.append("")
    out.append(
        "| Arm | Wall ms | Scan ms | Open Pass1+OutQ ms | Open Induce ms | Open Wire ms | Open Walk ms | Other/RLE1+CRC+NonOpen ms | Max codes | Mean codes | Max spelling B |"
    )
    out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for arm in ("C", "F", "T", "FT"):
        wall = med("seq", arm, "wall_ms")
        scan = med("seq", arm, "scan_ns") / 1e6
        dec = med("seq", arm, "decode_ns") / 1e6
        construct = med("seq", arm, "construct_ns") / 1e6
        induce = med("seq", arm, "induce_ns") / 1e6
        wire = med("seq", arm, "wire_ns") / 1e6
        pass1 = max(0.0, construct - induce - wire)
        walk = med("seq", arm, "walk_ns") / 1e6
        other = max(0.0, dec - construct - walk)
        calls = med("seq", arm, "calls")
        max_codes = int(med("seq", arm, "max_codes"))
        mean_codes = med("seq", arm, "sum_codes") / max(1.0, calls)
        max_sp = int(med("seq", arm, "max_spelling_used"))
        out.append(
            f"| {arm} | {wall:.1f} | {scan:.1f} | {pass1:.1f} | {induce:.1f} | {wire:.1f} | {walk:.1f} | {other:.1f} | "
            f"{max_codes} | {mean_codes:.1f} | {max_sp} |"
        )

    out.append("")
    out.append("## 4. Per-Thread Nanosecond CPU & Runqueue Contention (`schedstat`, medians in ms)")
    out.append("")
    out.append(
        "| Route | Arm | Wall ms | Main run ms | Scanner run ms (wait ms) | Workers run ms (wait ms) | Magic run ms | Total CPU ms | Scanner % of Wall | Workers/C CPU |"
    )
    out.append("|---|---|---:|---:|---|---|---:|---:|---:|---:|")
    for route in ROUTES:
        c_w_run = med(route, "C", "worker_run_ns") / 1e6
        for arm in ("C", "F", "T", "FT"):
            wall = med(route, arm, "wall_ms")
            m_run = med(route, arm, "main_run_ns") / 1e6
            s_run = med(route, arm, "scanner_run_ns") / 1e6
            s_wait = med(route, arm, "scanner_wait_ns") / 1e6
            w_run = med(route, arm, "worker_run_ns") / 1e6
            w_wait = med(route, arm, "worker_wait_ns") / 1e6
            mg_run = med(route, arm, "magic_run_ns") / 1e6
            tot = m_run + s_run + w_run + mg_run
            scan_pct = 100.0 * s_run / wall if wall > 0 else 0.0
            w_ratio = (w_run / c_w_run) if c_w_run > 0 else 0.0
            out.append(
                f"| {route} | {arm} | {wall:.1f} | {m_run:.1f} | {s_run:.1f} ({s_wait:.1f}) | "
                f"{w_run:.1f} ({w_wait:.1f}) | {mg_run:.1f} | {tot:.1f} | {scan_pct:.1f}% | {w_ratio:.4f} |"
            )

    return "\n".join(out)


def main() -> None:
    """Write `results/SUMMARY.md` and print the report."""
    report = analyze_timed() + "\n" + analyze_diag() + "\n"
    (RESULTS / "SUMMARY.md").write_text(report, encoding="utf-8")
    print(report)


if __name__ == "__main__":
    main()
