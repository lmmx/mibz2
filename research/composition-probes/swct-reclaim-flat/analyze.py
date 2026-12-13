"""Statistical analysis and summary table generator for SWCT + RC-Flat results."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(path: Path) -> list[dict[str, str]]:
    if not path.exists():
        return []
    with path.open("r", encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def paired_ratios(
    rows: list[dict[str, str]], route: str, arm: str, ref_arm: str, col: str
) -> list[float]:
    by_r: dict[int, dict[str, float]] = defaultdict(dict)
    for r in rows:
        if r["route"] == route:
            by_r[int(r["round"])][r["arm"]] = float(r[col])
    ratios = []
    for rnd in sorted(by_r):
        if arm in by_r[rnd] and ref_arm in by_r[rnd] and by_r[rnd][ref_arm] > 0:
            ratios.append(by_r[rnd][arm] / by_r[rnd][ref_arm])
    return ratios


def fmt_ratio(ratios: list[float]) -> str:
    if not ratios:
        return "—"
    med = statistics.median(ratios)
    s = sorted(ratios)
    lo = s[1] if len(s) >= 5 else s[0]
    hi = s[-2] if len(s) >= 5 else s[-1]
    wins = sum(1 for x in ratios if x < 1.0)
    return f"{med:.4f} [{lo:.4f},{hi:.4f}] ({wins}/{len(ratios)})"


def summarize_census() -> str:
    rows = load_tsv(RES / "census.tsv")
    if not rows:
        return ""
    lines = ["## Stage 0: Structural Census (Wikidata x1, 431 blocks, 233 Open)\n"]
    lines.append(
        "| Stage/Arm | Tour cap | Spell cap | Inline cap | Tour bytes | Peak blk | Peak pg | "
        "SWCT fb | RC comp | LIFO hits/puts | LONG dedup | RC peak stop | RC peak live |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for r in rows:
        tag = f"{r['stage']}/{r['arm']}" if r["stage"] != "census" else r["arm"]
        tcap = f"{int(r['tour_cap']) / 1024:.1f} KiB"
        scap = f"{int(r['spell_cap']) / 1024:.1f} KiB"
        icap = f"{int(r['inline_cap']) / 1024:.1f} KiB"
        tb = f"{int(r['swct_bytes']) / 1024 / 1024:.2f} MiB"
        pblk = f"{int(r['swct_peak_blk']) / 1024:.1f} KiB"
        lifo = int(r["rc_lifo_app"]) + int(r["rc_lifo_shf"]) + int(r["rc_lifo_rew"])
        puts = int(r["rc_puts"])
        lifo_s = f"{lifo}/{puts} ({100.0 * lifo / puts:.1f}%)" if puts else "—"
        lb = int(r["rc_lbands"])
        ld = int(r["rc_ldedup"])
        ld_s = f"{ld}/{lb} ({100.0 * ld / lb:.1f}%)" if lb else "—"
        pstop = f"{int(r['rc_pstop']) / 1024:.1f} KiB" if int(r["rc_pstop"]) else "—"
        plive = f"{int(r['rc_plive']) / 1024:.1f} KiB" if int(r["rc_plive"]) else "—"
        lines.append(
            f"| `{tag}` | {tcap} | {scap} | {icap} | {tb} | {pblk} | {r['swct_peak_pg']} | "
            f"{r['swct_fb']} | {r['rc_comp']} | {lifo_s} | {ld_s} | {pstop} | {plive} |"
        )
    return "\n".join(lines) + "\n"


def summarize_screen() -> str:
    rows = load_tsv(RES / "stage1_screen.tsv")
    if not rows:
        return ""
    arms = list(dict.fromkeys(r["arm"] for r in rows))
    lines = ["## Stage 1: Balanced Screen (`seq`, Wikidata x4)\n"]
    lines.append(
        "| Arm | Med proc CPU ms | CPU/U | CPU/C | CPU/FT | Med ticks | Med RSS MiB | RSS/U | Tour cap | Spell cap | Tour MiB (x4) |"
    )
    lines.append("|---|---:|---|---|---|---:|---:|---:|---:|---:|---:|")
    for arm in arms:
        arows = [r for r in rows if r["arm"] == arm]
        med_cpu = statistics.median(float(r["proc_cpu_ms"]) for r in arows)
        med_ticks = statistics.median(float(r["ticks"]) for r in arows)
        med_rss = statistics.median(float(r["hwm_kib"]) for r in arows) / 1024.0
        r_u = fmt_ratio(paired_ratios(rows, "seq", arm, "U", "proc_cpu_ms")) if arm != "U" else "1.0000"
        r_c = fmt_ratio(paired_ratios(rows, "seq", arm, "C", "proc_cpu_ms")) if arm != "C" else "1.0000"
        r_ft = fmt_ratio(paired_ratios(rows, "seq", arm, "FT", "proc_cpu_ms")) if arm != "FT" else "1.0000"
        rss_u = (
            f"{statistics.median(paired_ratios(rows, 'seq', arm, 'U', 'hwm_kib')):.4f}"
            if arm != "U"
            else "1.0000"
        )
        tcap = max(int(r["tour_cap"]) for r in arows) / 1024.0
        scap = max(int(r["spell_cap"]) for r in arows) / 1024.0
        tmib = max(int(r["swct_bytes"]) for r in arows) / (1024.0 * 1024.0)
        lines.append(
            f"| `{arm}` | {med_cpu:.1f} | {r_u} | {r_c} | {r_ft} | {med_ticks:.0f} | "
            f"{med_rss:.1f} | {rss_u} | {tcap:.0f} KiB | {scap:.0f} KiB | {tmib:.2f} |"
        )
    return "\n".join(lines) + "\n"


def summarize_confirm(filename: str = "stage2_confirm.tsv", title: str = "Stage 2: Multi-Route Paired Confirmation") -> str:
    rows = load_tsv(RES / filename)
    if not rows:
        return ""
    routes = list(dict.fromkeys(r["route"] for r in rows))
    arms = list(dict.fromkeys(r["arm"] for r in rows))
    lines = [f"## {title} (Wikidata x4)\n"]
    lines.append(
        "| Route | Arm | Med CPU ms | CPU/U | CPU/C | CPU/FT | Ticks/U | Wall/U | Med RSS MiB | RSS/U | RSS/FT |"
    )
    lines.append("|---|---|---:|---|---|---|---|---|---:|---:|---:|")
    for route in routes:
        for arm in arms:
            arows = [r for r in rows if r["route"] == route and r["arm"] == arm]
            if not arows:
                continue
            med_cpu = statistics.median(float(r["proc_cpu_ms"]) for r in arows)
            med_rss = statistics.median(float(r["hwm_kib"]) for r in arows) / 1024.0
            c_u = fmt_ratio(paired_ratios(rows, route, arm, "U", "proc_cpu_ms")) if arm != "U" else "1.0000"
            c_c = fmt_ratio(paired_ratios(rows, route, arm, "C", "proc_cpu_ms")) if arm != "C" else "1.0000"
            c_ft = fmt_ratio(paired_ratios(rows, route, arm, "FT", "proc_cpu_ms")) if arm != "FT" else "1.0000"
            t_u = (
                f"{statistics.median(paired_ratios(rows, route, arm, 'U', 'ticks')):.4f}"
                if arm != "U"
                else "1.0000"
            )
            w_u = (
                f"{statistics.median(paired_ratios(rows, route, arm, 'U', 'wall_ms')):.4f}"
                if arm != "U"
                else "1.0000"
            )
            r_u = (
                f"{statistics.median(paired_ratios(rows, route, arm, 'U', 'hwm_kib')):.4f}"
                if arm != "U"
                else "1.0000"
            )
            r_ft = (
                f"{statistics.median(paired_ratios(rows, route, arm, 'FT', 'hwm_kib')):.4f}"
                if arm != "FT"
                else "1.0000"
            )
            lines.append(
                f"| `{route}` | `{arm}` | {med_cpu:.1f} | {c_u} | {c_c} | {c_ft} | {t_u} | {w_u} | "
                f"{med_rss:.1f} | {r_u} | {r_ft} |"
            )
    return "\n".join(lines) + "\n"


def summarize_diag() -> str:
    rows = load_tsv(RES / "stage3_diag.tsv")
    if not rows:
        return ""
    routes = list(dict.fromkeys(r["route"] for r in rows))
    arms = list(dict.fromkeys(r["arm"] for r in rows))
    lines = ["## Stage 3: Stage-by-Stage & Per-Thread Schedstat Dissection (Wikidata x4)\n"]
    lines.append(
        "| Route | Arm | CPU ms | Induce ms | Wire ms | Walk P1 ms | Walk P2 ms | Walk Tot ms | "
        "Scan run ms | Work run ms | Crossover W* |"
    )
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for route in routes:
        for arm in arms:
            arows = [r for r in rows if r["route"] == route and r["arm"] == arm]
            if not arows:
                continue
            med = lambda k: statistics.median(float(r[k]) for r in arows)
            sc = med("sc_run_ns") / 1e6
            wk = med("wk_run_ns") / 1e6
            wstar = f"{wk / sc:.2f}" if sc > 1.0 else "N/A"
            lines.append(
                f"| `{route}` | `{arm}` | {med('proc_cpu_ms'):.1f} | {med('ind_ns')/1e6:.1f} | "
                f"{med('wire_ns')/1e6:.1f} | {med('wp1_ns')/1e6:.1f} | {med('wp2_ns')/1e6:.1f} | "
                f"{med('wtot_ns')/1e6:.1f} | {sc:.1f} | {wk:.1f} | {wstar} |"
            )
    return "\n".join(lines) + "\n"


def main() -> None:
    out = "\n".join(
        s
        for s in [
            summarize_census(),
            summarize_screen(),
            summarize_confirm("stage2_confirm.tsv", "Stage 2: Multi-Route Paired Confirmation"),
            summarize_confirm("stage2_mono.tsv", "Stage 2b: Monomorphized Winner vs Unmodified Stock U"),
            summarize_diag(),
        ]
        if s
    )
    print(out)
    (RES / "SUMMARY.md").write_text(out, encoding="utf-8")


if __name__ == "__main__":
    main()
