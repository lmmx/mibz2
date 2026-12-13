"""Statistical analysis and table generation for PriorityRingTour + SplitFlat."""

import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def read_tsv(path: Path) -> list[dict]:
    if not path.exists():
        return []
    lines = path.read_text(encoding="utf-8").splitlines()
    if len(lines) < 2:
        return []
    hdr = lines[0].split("\t")
    return [dict(zip(hdr, ln.split("\t"))) for ln in lines[1:]]


def med(xs: list[float]) -> float:
    return statistics.median(xs)


def ci_order(xs: list[float]) -> tuple[float, float]:
    s = sorted(xs)
    n = len(s)
    if n >= 7:
        return s[1], s[-2]
    if n >= 5:
        return s[0], s[-1]
    return s[0], s[-1]


def analyze_census():
    rows = read_tsv(RES / "census.tsv")
    if not rows:
        return
    print("## Stage 1: Exact Structural Census (233 Large Open Blocks, Wikidata x1)")
    print(
        "| Arm | Open | Tour | Ovf | WS Cap | Spell Cap | RefT Cap | PeakPg Avg/Max | Evict | Regen Visits | Sw/blk | Codes Avg/Max | Long Live Avg/Max | Scratch Max | CPU ms |"
    )
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for r in rows:
        n_open = max(1, int(r["open"]))
        ws_k = int(r["ws_cap"]) / 1024
        sp_k = int(r["spell_cap"]) / 1024
        rt_k = int(r["ref_tour_cap"]) / 1024
        pk_avg = int(r["sum_peak_pages"]) / n_open
        pk_max = int(r["max_peak_pages"])
        sw_avg = int(r["phase_sw"]) / n_open
        c_avg = int(r["sum_codes"]) / n_open
        c_max = int(r["max_codes"])
        ll_avg = int(r["sum_spell_live"]) / n_open / 1024
        ll_max = int(r["max_spell_live"]) / 1024
        sc_max = int(r["max_scratch"]) / 1024
        print(
            f"| `{r['arm']}` | {r['open']} | {r['tour']} | {r['ind_ovf']} | "
            f"{ws_k:.0f}K | {sp_k:.0f}K | {rt_k:.0f}K | "
            f"{pk_avg:.1f}/{pk_max} | {r['evicted']} | {int(r['regen_visits']):,} | "
            f"{sw_avg:.1f} | {c_avg:.0f}/{c_max} | {ll_avg:.1f}/{ll_max:.1f}K | "
            f"{sc_max:.1f}K | {float(r['ru_cpu_ms']):.1f} |"
        )
    print()


def analyze_grid(name: str):
    rows = read_tsv(RES / f"{name}.tsv")
    if not rows:
        return
    print(f"## Paired Grid: `{name}`")
    by_route_round = defaultdict(dict)
    routes = []
    arms = []
    for r in rows:
        rt = r["route"]
        am = r["arm"]
        rd = int(r["round"])
        if rt not in routes:
            routes.append(rt)
        if am not in arms:
            arms.append(am)
        by_route_round[(rt, rd)][am] = r

    for rt in routes:
        rounds = sorted({rd for (r2, rd) in by_route_round if r2 == rt})
        print(f"\n### Route `{rt}` ({len(rounds)} paired rounds)")
        print(
            "| Arm | CPU ms | CPU/S [lo,hi] (wins) | CPU/FT | Ticks/S | Wall ms | Wall/S | RSS MiB | RSS/S | minflt | Evict | Ovf |"
        )
        print("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for am in arms:
            cpus, ticks, walls, rsss, mfs, evs, ovs = [], [], [], [], [], [], []
            r_cpu_s, r_cpu_ft, r_tik_s, r_wall_s, r_rss_s = [], [], [], [], []
            wins_s = 0
            for rd in rounds:
                d = by_route_round[(rt, rd)]
                if am not in d:
                    continue
                x = d[am]
                cpu = float(x["ru_cpu_ms"])
                tik = float(x["ticks"])
                wal = float(x["wall_ms"])
                rss = float(x["hwm_kib"]) / 1024.0
                cpus.append(cpu)
                ticks.append(tik)
                walls.append(wal)
                rsss.append(rss)
                mfs.append(float(x["minflt"]))
                evs.append(int(x["evicted"]))
                ovs.append(int(x["ind_ovf"]))
                if "S" in d:
                    s = d["S"]
                    scpu = float(s["ru_cpu_ms"])
                    r_cpu_s.append(cpu / scpu)
                    if cpu < scpu:
                        wins_s += 1
                    stik = float(s["ticks"])
                    if stik > 0:
                        r_tik_s.append(tik / stik)
                    r_wall_s.append(wal / float(s["wall_ms"]))
                    r_rss_s.append(rss / (float(s["hwm_kib"]) / 1024.0))
                if "FT" in d:
                    r_cpu_ft.append(cpu / float(d["FT"]["ru_cpu_ms"]))
            if not cpus:
                continue
            lo, hi = ci_order(r_cpu_s) if r_cpu_s else (1.0, 1.0)
            cpu_s_str = (
                f"**{med(r_cpu_s):.4f}** [{lo:.4f},{hi:.4f}] ({wins_s}/{len(r_cpu_s)})"
                if r_cpu_s
                else "-"
            )
            cpu_ft_str = f"{med(r_cpu_ft):.4f}" if r_cpu_ft else "-"
            tik_s_str = f"{med(r_tik_s):.4f}" if r_tik_s else "-"
            wall_s_str = f"{med(r_wall_s):.4f}" if r_wall_s else "-"
            rss_s_str = f"{med(r_rss_s):.4f}" if r_rss_s else "-"
            print(
                f"| `{am}` | {med(cpus):.1f} | {cpu_s_str} | {cpu_ft_str} | {tik_s_str} | "
                f"{med(walls):.1f} | {wall_s_str} | {med(rsss):.1f} | {rss_s_str} | "
                f"{med(mfs):.0f} | {int(med(evs))} | {int(med(ovs))} |"
            )


def analyze_diag():
    rows = read_tsv(RES / "diag.tsv")
    if not rows:
        return
    print("\n## Stage & Per-Thread Schedstat Dissection (`diag.tsv`)")
    by_ra = defaultdict(list)
    for r in rows:
        by_ra[(r["route"], r["arm"])].append(r)
    print(
        "| Route | Arm | CPU ms | Induce ms | Wire ms | Walk ms | Scan Run ms | Work Run ms | RSS MiB |"
    )
    print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
    for (rt, am), xs in sorted(by_ra.items()):
        print(
            f"| `{rt}` | `{am}` | {med([float(x['ru_cpu_ms']) for x in xs]):.1f} | "
            f"{med([int(x['d_induce'])/1e6 for x in xs]):.1f} | "
            f"{med([int(x['d_wire'])/1e6 for x in xs]):.1f} | "
            f"{med([int(x['d_walk'])/1e6 for x in xs]):.1f} | "
            f"{med([int(x['d_scan_r'])/1e6 for x in xs]):.1f} | "
            f"{med([int(x['d_work_r'])/1e6 for x in xs]):.1f} | "
            f"{med([int(x['hwm_kib'])/1024 for x in xs]):.1f} |"
        )


def main():
    which = set(sys.argv[1:])
    if not which or "census" in which:
        analyze_census()
    if not which or "screen" in which:
        analyze_grid("screen")
    if not which or "confirm" in which:
        analyze_grid("confirm")
    if not which or "diag" in which:
        analyze_diag()


if __name__ == "__main__":
    main()
