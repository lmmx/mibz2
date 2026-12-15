"""Statistical analysis for L1-tiled fused Tour-RLE1-CRC32 + Inline3-CompactFlat."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(path: Path) -> list[dict]:
    """Load a tab-separated results table into a list of row dicts."""
    with path.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(vals: list[float]) -> float:
    """Return the median of a non-empty float sequence."""
    return statistics.median(vals)


def order_bounds(vals: list[float]) -> tuple[float, float]:
    """Return [2nd, n-1] order-statistic bounds for n >= 7, else [min, max]."""
    s = sorted(vals)
    if len(s) >= 7:
        return s[1], s[-2]
    return s[0], s[-1]


def summarize_grid(path: Path, title: str, arms_order: list[str]) -> str:
    """Render paired median CPU, wall, RSS, and capacity tables for a timed grid."""
    rows = load_tsv(path)
    by_route_round = defaultdict(dict)
    routes = []
    for r in rows:
        rt = r["route"]
        if rt not in routes:
            routes.append(rt)
        by_route_round[(rt, int(r["round"]))][r["arm"]] = r

    lines = [f"## {title} (`{path.name}`)\n"]
    for rt in routes:
        rnds = sorted(rnd for (rr, rnd) in by_route_round if rr == rt)
        lines.append(f"### Route: `{rt}` ({len(rnds)} paired rounds)\n")
        lines.append(
            "| Arm | Med CPU ms | Paired CPU/C [ord] (wins) | Paired CPU/U | Paired CPU/FT | Med Wall ms | Paired Wall/C | Med RSS MiB | RSS/C | minflt | tour_extra KiB | flat_scr KiB | spell KiB |"
        )
        lines.append("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for arm in arms_order:
            avail = [
                by_route_round[(rt, rnd)][arm] for rnd in rnds if arm in by_route_round[(rt, rnd)]
            ]
            if not avail:
                continue
            cpus = [float(x["proc_cpu_ms"]) for x in avail]
            walls = [float(x["wall_ms"]) for x in avail]
            rsss = [float(x["rss_kib"]) / 1024.0 for x in avail]
            flts = [float(x["minflt"]) for x in avail]
            tex = med([float(x["tour_extra_cap"]) / 1024.0 for x in avail])
            fsc = med([float(x["flat_scr_cap"]) / 1024.0 for x in avail])
            spc = med([float(x["spell_cap"]) / 1024.0 for x in avail])

            def paired_ratio(ref_arm: str, field: str):
                ratios = []
                wins = 0
                for rnd in rnds:
                    d = by_route_round[(rt, rnd)]
                    if arm in d and ref_arm in d:
                        a = float(d[arm][field])
                        b = float(d[ref_arm][field])
                        if b > 0:
                            ratios.append(a / b)
                            if a < b:
                                wins += 1
                return ratios, wins

            r_c, w_c = paired_ratio("C", "proc_cpu_ms")
            r_u, _ = paired_ratio("U", "proc_cpu_ms")
            r_ft, _ = paired_ratio("FT", "proc_cpu_ms")
            rw_c, _ = paired_ratio("C", "wall_ms")
            rr_c, _ = paired_ratio("C", "rss_kib")

            if r_c:
                lo, hi = order_bounds(r_c)
                rc_str = f"{med(r_c):.4f} [{lo:.4f},{hi:.4f}] ({w_c}/{len(r_c)})"
            else:
                rc_str = "—"
            ru_str = f"{med(r_u):.4f}" if r_u else "—"
            rft_str = f"{med(r_ft):.4f}" if r_ft else "—"
            rw_str = f"{med(rw_c):.4f}" if rw_c else "—"
            rr_str = f"{med(rr_c):.4f}" if rr_c else "—"
            lines.append(
                f"| `{arm}` | {med(cpus):.1f} | {rc_str} | {ru_str} | {rft_str} | {med(walls):.1f} | {rw_str} | {med(rsss):.1f} | {rr_str} | {med(flts):.0f} | {tex:.0f} | {fsc:.0f} | {spc:.0f} |"
            )
        lines.append("")
    return "\n".join(lines)


def summarize_diag(path: Path) -> str:
    """Render stage timings and mechanism counters from a diagnostic TSV."""
    rows = load_tsv(path)
    by_ra = defaultdict(list)
    for r in rows:
        by_ra[(r["route"], r["arm"])].append(r)
    lines = [f"## Diagnostic Stage & Mechanism Dissection (`{path.name}`)\n"]
    lines.append(
        "| Route | Arm | CPU ms | Induce ms | Wire ms | Route/Walk ms | Spell ms | RLE+CRC ms | Codes avg (max) | Spell live KiB | Scratch max KiB | Inline3 hits | LONG dedup | Tiles clean/hit/seam |"
    )
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---|---|---|")
    for route in ["seq", "bz_w2", "pool_w2"]:
        for arm in ["C", "FT", "PT", "T_L1", "IF_PT", "IFT_L1"]:
            xs = by_ra.get((route, arm), [])
            if not xs:
                continue
            cpu = med([float(x["proc_cpu_ms"]) for x in xs])
            ind = med([float(x["d_induce"]) / 1e6 for x in xs])
            wir = med([float(x["d_wire"]) / 1e6 for x in xs])
            rt = med([float(x["d_route"]) / 1e6 for x in xs])
            sp = med([float(x["d_spell"]) / 1e6 for x in xs])
            rc = med([float(x["d_rlecrc"]) / 1e6 for x in xs])
            calls = int(xs[0]["calls"]) or 1
            avgc = int(xs[0]["d_sumc"]) / calls
            maxc = int(xs[0]["d_maxc"])
            avgsp = int(xs[0]["d_sumsp"]) / calls / 1024.0
            maxscr = int(xs[0]["d_maxscr"]) / 1024.0
            ptot = int(xs[0]["d_puttot"])
            pi3 = int(xs[0]["d_puti3"])
            i3_str = f"{pi3 / ptot * 100:.1f}% ({pi3}/{ptot})" if ptot else "—"
            ls = int(xs[0]["d_lseal"])
            lh = int(xs[0]["d_lhit"])
            ld_str = f"{lh / ls * 100:.1f}% ({lh}/{ls})" if ls else "—"
            tc, th, ts = int(xs[0]["d_tclean"]), int(xs[0]["d_thit"]), int(xs[0]["d_tseam"])
            t_str = f"{tc}/{th}/{ts}" if (tc + th + ts) else "—"
            lines.append(
                f"| `{route}` | `{arm}` | {cpu:.1f} | {ind:.1f} | {wir:.1f} | {rt:.1f} | {sp:.1f} | {rc:.1f} | {avgc:.0f} ({maxc}) | {avgsp:.1f} | {maxscr:.1f} | {i3_str} | {ld_str} | {t_str} |"
            )
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    """Summarize Stage 1, Stage 2, and diagnostic TSV files into results/SUMMARY.md."""
    parts = []
    arms = ["U", "C", "FT", "PT", "T_L1", "IF_PT", "IFT_L1"]
    s1 = RES / "stage1_screen.tsv"
    if s1.exists():
        parts.append(summarize_grid(s1, "Stage 1 Screen (7 arms x 3 routes)", arms))
    s2 = RES / "stage2_confirm.tsv"
    if s2.exists():
        parts.append(summarize_grid(s2, "Stage 2 Confirmation", arms))
    dg = RES / "diag.tsv"
    if dg.exists():
        parts.append(summarize_diag(dg))
    out = "\n".join(parts)
    (RES / "SUMMARY.md").write_text(out, encoding="utf-8")
    print(out)


if __name__ == "__main__":
    main()
