"""Analyze stage1_screen, rss_w8, stage2_confirm, and diag TSVs with exact paired ratios."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def load_tsv(path: Path) -> list[dict]:
    """Load a tab-separated file into a list of dicts."""
    if not path.exists():
        return []
    with path.open("r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def median(vals: list[float]) -> float:
    """Return median of non-empty list."""
    return statistics.median(vals)


def summarize_paired(rows: list[dict], title: str) -> None:
    """Print paired `proc_cpu_ms`, `cpu_ticks`, `wall_ms`, `hwm_kib` ratios vs `U`, `C`, and `FT`."""
    if not rows:
        print(f"=== {title}: NO DATA ===")
        return
    print(f"\n=== {title} ===")
    by_route_round: dict[tuple[str, str], dict[str, dict]] = defaultdict(dict)
    routes = []
    arms = []
    for row in rows:
        r = row["route"]
        m = row["mode"]
        if r not in routes:
            routes.append(r)
        if m not in arms:
            arms.append(m)
        by_route_round[(r, row["round"])][m] = row

    for route in routes:
        print(f"\n--- Route: {route} ---")
        print(
            f"{'Arm':10s} | {'MedCPU':>8s} | {'CPU/U':>7s} | {'CPU/C':>7s} | {'CPU/FT':>7s} | "
            f"{'Ticks/U':>7s} | {'Wall/U':>7s} | {'RSS MiB':>7s} | {'RSS/U':>6s} | {'TourK':>6s} | {'ShrK':>5s} | {'SpelK':>5s} | {'Drn':>5s} | {'Rel':>4s}"
        )
        print("-" * 132)
        rounds = sorted({rnd for (rt, rnd) in by_route_round if rt == route}, key=int)
        for arm in arms:
            cpus = []
            cpu_u, cpu_c, cpu_ft = [], [], []
            tck_u, wall_u, rss_u = [], [], []
            rss_vals = []
            tour_k, shr_k, spel_k, drn, rel = [], [], [], [], []
            wins_u = 0
            for rnd in rounds:
                cell = by_route_round[(route, rnd)]
                if arm not in cell:
                    continue
                cur = cell[arm]
                cval = float(cur["proc_cpu_ms"])
                cpus.append(cval)
                rss_vals.append(float(cur["hwm_kib"]) / 1024.0)
                tour_k.append(int(cur["peak_tour_cap"]) / 1024.0)
                shr_k.append(int(cur["peak_shared_cap"]) / 1024.0)
                spel_k.append(int(cur["peak_spelling_cap"]) / 1024.0)
                drn.append(int(cur["drains"]))
                rel.append(int(cur["direct_reliefs"]))
                if "U" in cell:
                    u = cell["U"]
                    r_cpu = cval / float(u["proc_cpu_ms"])
                    cpu_u.append(r_cpu)
                    if r_cpu < 1.0:
                        wins_u += 1
                    tck_u.append(float(cur["cpu_ticks"]) / max(1.0, float(u["cpu_ticks"])))
                    wall_u.append(float(cur["wall_ms"]) / float(u["wall_ms"]))
                    rss_u.append(float(cur["hwm_kib"]) / float(u["hwm_kib"]))
                if "C" in cell:
                    cpu_c.append(cval / float(cell["C"]["proc_cpu_ms"]))
                if "FT" in cell:
                    cpu_ft.append(cval / float(cell["FT"]["proc_cpu_ms"]))
            if not cpus:
                continue
            def fmt(xs):
                return f"{median(xs):.4f}" if xs else "   n/a "
            print(
                f"{arm:10s} | {median(cpus):8.1f} | {fmt(cpu_u):>7s} | {fmt(cpu_c):>7s} | {fmt(cpu_ft):>7s} | "
                f"{fmt(tck_u):>7s} | {fmt(wall_u):>7s} | {median(rss_vals):7.2f} | {fmt(rss_u):>6s} | "
                f"{median(tour_k):6.1f} | {median(shr_k):5.1f} | {median(spel_k):5.1f} | "
                f"{int(median(drn)):5d} | {int(median(rel)):4d}  ({wins_u}/{len(cpu_u)}<U)"
            )


def summarize_diag(rows: list[dict]) -> None:
    """Print stage-by-stage dissection medians."""
    if not rows:
        return
    print("\n=== Diagnostic Stage Dissection (medians, ms) ===")
    by_rm: dict[tuple[str, str], list[dict]] = defaultdict(list)
    for r in rows:
        by_rm[(r["route"], r["mode"])].append(r)
    print(
        f"{'Route':7s} {'Arm':10s} | {'ProcCPU':>7s} {'Pass1':>6s} {'Induce':>6s} {'Wire':>5s} {'Walk':>6s} {'RLE':>5s} | "
        f"{'Codes':>5s} {'SpelK':>5s} {'Dedup%':>6s} {'Monoid%':>7s} {'CleanS%':>7s}"
    )
    print("-" * 110)
    for (route, arm), grp in sorted(by_rm.items()):
        pcpu = median([float(x["proc_cpu_ms"]) for x in grp])
        c_ns = median([float(x["construct_ns"]) for x in grp])
        i_ns = median([float(x["induce_ns"]) for x in grp])
        w_ns = median([float(x["wire_ns"]) for x in grp])
        p1_ns = max(0.0, c_ns - i_ns - w_ns)
        wk_ns = median([float(x["walk_ns"]) for x in grp])
        rle_ns = median([float(x["rle_ns"]) for x in grp])
        codes = median([float(x["max_codes"]) for x in grp])
        spelk = median([float(x["max_spelling_used"]) for x in grp]) / 1024.0
        ltot = median([float(x["long_total"]) for x in grp])
        lhit = median([float(x["long_dedup_hits"]) for x in grp])
        mh = median([float(x["monoid_hits"]) for x in grp])
        mm = median([float(x["monoid_misses"]) for x in grp])
        cs = median([float(x["clean_stripes"]) for x in grp])
        ds = median([float(x["dirty_stripes"]) for x in grp])
        dedup_pct = (100.0 * lhit / ltot) if ltot > 0 else 0.0
        mon_pct = (100.0 * mh / (mh + mm)) if (mh + mm) > 0 else 0.0
        cs_pct = (100.0 * cs / (cs + ds)) if (cs + ds) > 0 else 0.0
        print(
            f"{route:7s} {arm:10s} | {pcpu:7.1f} {p1_ns/1e6:6.1f} {i_ns/1e6:6.1f} {w_ns/1e6:5.1f} {wk_ns/1e6:6.1f} {rle_ns/1e6:5.1f} | "
            f"{int(codes):5d} {spelk:5.1f} {dedup_pct:5.1f}% {mon_pct:6.1f}% {cs_pct:6.1f}%"
        )


def main() -> None:
    """Score all present result TSVs."""
    summarize_paired(load_tsv(RESULTS / "stage1_screen.tsv"), "Stage 1: 9-Arm Mechanism Screen")
    summarize_paired(load_tsv(RESULTS / "rss_w8.tsv"), "8-Worker RSS & CPU Scaling Audit")
    summarize_paired(load_tsv(RESULTS / "stage2_confirm.tsv"), "Stage 2: 7-Route Confirmation")
    summarize_diag(load_tsv(RESULTS / "diag.tsv"))


if __name__ == "__main__":
    main()
