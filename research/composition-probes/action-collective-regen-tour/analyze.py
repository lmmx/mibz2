"""Statistical analysis and summary table generator for action-collective-regen-tour."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(path: Path) -> list[dict[str, str]]:
    """Run load_tsv."""
    if not path.exists():
        return []
    with path.open("r", encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(vals: list[float]) -> float:
    """Run med."""
    return statistics.median(vals)


def fmt_ci(vals: list[float]) -> str:
    """Run fmt_ci."""
    s = sorted(vals)
    if len(s) >= 5:
        return f"[{s[1]:.4f},{s[-2]:.4f}]"
    return f"[{s[0]:.4f},{s[-1]:.4f}]"


def analyze_census() -> str:
    """Run analyze_census."""
    rows = load_tsv(RES / "census_x1.tsv")
    if not rows:
        return ""
    lines = [
        "## Stage 0: Exact Structural, Memory & Action Census (`x1` Wikidata, 233 Open Blocks, 26,567,581 Steps)\n",
        "| Arm | Mean codes | Short codes | Long codes | Mean spell KiB | Peak spell KiB | Peak TM-scratch KiB | Peak Tour KiB | Peak Short-tab KiB | Lit % | SWAR-4 hits (% of steps) | Induce ms | Phase1 ms | Phase2 ms |",
        "|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|",
    ]
    for r in rows:
        arm = r["arm"]
        mc = int(r["d_sum_codes"]) / 233.0
        sc = int(r["d_sum_short"]) / 233.0
        lc = int(r["d_sum_long"]) / 233.0
        ms = int(r["d_sum_spell"]) / 233.0 / 1024.0
        ps = int(r["peak_spell_used"]) / 1024.0
        ptm = int(r["peak_tm_cap"]) / 1024.0
        ptour = int(r["peak_tour_b"]) / 1024.0
        pshort = int(r["peak_short_b"]) / 1024.0
        lit = int(r["d_lit"])
        sw4 = int(r["d_swar4"])
        tot = int(r["visits"]) or 1
        lit_pct = 100.0 * lit / tot if lit > 0 else 0.0
        sw4_pct = 100.0 * (4 * sw4) / tot if sw4 > 0 else 0.0
        ind_ms = int(r["d_induce_ns"]) / 1e6
        p1_ms = int(r["d_p1_ns"]) / 1e6
        p2_ms = int(r["d_p2_ns"]) / 1e6
        lines.append(
            f"| `{arm}` | {mc:.1f} | {sc:.1f} | {lc:.1f} | {ms:.1f} | {ps:.1f} | {ptm:.1f} | {ptour:.1f} | {pshort:.1f} | "
            f"{lit_pct:.1f}% | {sw4:,} ({sw4_pct:.1f}%) | {ind_ms:.1f} | {p1_ms:.1f} | {p2_ms:.1f} |"
        )
    return "\n".join(lines) + "\n"


def analyze_stage1() -> str:
    """Run analyze_stage1."""
    rows = load_tsv(RES / "stage1_seq.tsv")
    if not rows:
        return ""
    by_round: dict[str, dict[str, dict[str, str]]] = defaultdict(dict)
    for r in rows:
        by_round[r["round"]][r["arm"]] = r
    arms = list(dict.fromkeys(r["arm"] for r in rows))
    n_rounds = len(by_round)
    lines = [
        f"\n## Stage 1: 7-Arm Paired `seq` Screen ({n_rounds} Balanced Rounds, Wikidata `x4`)\n",
        "| Arm | Med CPU ms | Paired `CPU/S` [ord2..-2] | Wins `<S` | Paired `CPU/FT_Ref` | Paired `ticks/S` | Paired `wall/S` | Med RSS MiB | Paired `RSS/S` | Peak Tour KiB | Peak Spell KiB | Peak TM KiB |",
        "|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for arm in arms:
        cpus = [float(by_round[rd][arm]["proc_cpu_ms"]) for rd in sorted(by_round)]
        cpu_s = [
            float(by_round[rd][arm]["proc_cpu_ms"]) / float(by_round[rd]["S"]["proc_cpu_ms"])
            for rd in sorted(by_round)
        ]
        cpu_ft = [
            float(by_round[rd][arm]["proc_cpu_ms"]) / float(by_round[rd]["FT_Ref"]["proc_cpu_ms"])
            for rd in sorted(by_round)
        ]
        ticks_s = [
            float(by_round[rd][arm]["ticks"]) / max(1.0, float(by_round[rd]["S"]["ticks"]))
            for rd in sorted(by_round)
        ]
        wall_s = [
            float(by_round[rd][arm]["wall_ms"]) / float(by_round[rd]["S"]["wall_ms"])
            for rd in sorted(by_round)
        ]
        rss_vals = [float(by_round[rd][arm]["hwm_kib"]) / 1024.0 for rd in sorted(by_round)]
        rss_s = [
            float(by_round[rd][arm]["hwm_kib"]) / float(by_round[rd]["S"]["hwm_kib"])
            for rd in sorted(by_round)
        ]
        wins = sum(1 for x in cpu_s if x < 1.0)
        tour_k = max(int(by_round[rd][arm]["peak_tour_b"]) for rd in by_round) / 1024.0
        spell_k = max(int(by_round[rd][arm]["peak_spell_used"]) for rd in by_round) / 1024.0
        tm_k = max(int(by_round[rd][arm]["peak_tm_cap"]) for rd in by_round) / 1024.0
        lines.append(
            f"| `{arm}` | {med(cpus):.1f} | **{med(cpu_s):.4f}** {fmt_ci(cpu_s)} | {wins}/{n_rounds} | "
            f"{med(cpu_ft):.4f} | {med(ticks_s):.4f} | {med(wall_s):.4f} | {med(rss_vals):.1f} | "
            f"{med(rss_s):.4f} | {tour_k:.1f} | {spell_k:.1f} | {tm_k:.1f} |"
        )
    return "\n".join(lines) + "\n"


def analyze_stage2() -> str:
    """Run analyze_stage2."""
    rows = load_tsv(RES / "stage2_multiroute.tsv")
    if not rows:
        return ""
    by_route: dict[str, dict[str, dict[str, dict[str, str]]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for r in rows:
        by_route[r["route"]][r["round"]][r["arm"]] = r
    arms = list(dict.fromkeys(r["arm"] for r in rows))
    routes = [
        rt
        for rt in [
            "seq",
            "bz_w1",
            "bz_w2",
            "bz_w3",
            "bz_w8",
            "bz_w8_s16",
            "pool_w1",
            "pool_w2",
            "pool_w3",
            "pool_w8",
        ]
        if rt in by_route
    ]
    n_rounds = len(next(iter(by_route.values())))
    lines = [
        f"\n## Stage 2: Multi-Route Public `BzReader` & `decode_pooled` Confirmation ({n_rounds} Balanced Rounds, Wikidata `x4`)\n",
        "| Route | Arm | Med CPU ms | Paired `CPU/S` [ord2..-2] | Wins `<S` | Paired `CPU/FT_Ref` | Paired `ticks/S` | Paired `wall/S` | Med RSS MiB | Paired `RSS/S` | Med minflt |",
        "|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for rt in routes:
        rds = sorted(by_route[rt].keys())
        for arm in arms:
            if not all(arm in by_route[rt][rd] and "S" in by_route[rt][rd] for rd in rds):
                continue
            cpus = [float(by_route[rt][rd][arm]["proc_cpu_ms"]) for rd in rds]
            cpu_s = [
                float(by_route[rt][rd][arm]["proc_cpu_ms"])
                / float(by_route[rt][rd]["S"]["proc_cpu_ms"])
                for rd in rds
            ]
            cpu_ft = [
                float(by_route[rt][rd][arm]["proc_cpu_ms"])
                / float(by_route[rt][rd]["FT_Ref"]["proc_cpu_ms"])
                for rd in rds
            ]
            ticks_s = [
                float(by_route[rt][rd][arm]["ticks"])
                / max(1.0, float(by_route[rt][rd]["S"]["ticks"]))
                for rd in rds
            ]
            wall_s = [
                float(by_route[rt][rd][arm]["wall_ms"]) / float(by_route[rt][rd]["S"]["wall_ms"])
                for rd in rds
            ]
            rss_vals = [float(by_route[rt][rd][arm]["hwm_kib"]) / 1024.0 for rd in rds]
            rss_s = [
                float(by_route[rt][rd][arm]["hwm_kib"]) / float(by_route[rt][rd]["S"]["hwm_kib"])
                for rd in rds
            ]
            minflts = [float(by_route[rt][rd][arm]["minflt"]) for rd in rds]
            wins = sum(1 for x in cpu_s if x < 1.0)
            lines.append(
                f"| `{rt}` | `{arm}` | {med(cpus):.1f} | **{med(cpu_s):.4f}** {fmt_ci(cpu_s)} | {wins}/{len(rds)} | "
                f"{med(cpu_ft):.4f} | {med(ticks_s):.4f} | {med(wall_s):.4f} | {med(rss_vals):.1f} | "
                f"{med(rss_s):.4f} | {med(minflts):.0f} |"
            )
    return "\n".join(lines) + "\n"


def analyze_diag() -> str:
    """Run analyze_diag."""
    rows = load_tsv(RES / "diag_x4.tsv")
    if not rows:
        return ""
    by_key: dict[tuple[str, str], list[dict[str, str]]] = defaultdict(list)
    for r in rows:
        by_key[(r["route"], r["arm"])].append(r)
    lines = [
        "\n## Stage 3: Per-Stage & Per-Thread `schedstat` Dissection (Wikidata `x4`, medians in ms)\n",
        "| Route | Arm | Proc CPU | Pass1 | Induce | Wire | Phase1 Route | Phase2 Spell | Scanner Run | Worker Run | Worker Wait | RSS MiB |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for route in ("seq", "bz_w2", "bz_w8", "pool_w2", "pool_w8"):
        for arm in ["C", "FT_Ref", "SLF_Pool", "SLF_Action", "SLF_Col4", "SLF_Regen", "NSD_Action"]:
            rs = by_key.get((route, arm))
            if not rs:
                continue
            lines.append(
                f"| `{route}` | `{arm}` | {med([float(x['proc_cpu_ms']) for x in rs]):.1f} | "
                f"{med([int(x['d_pass1_ns']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_induce_ns']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_wire_ns']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_p1_ns']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_p2_ns']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_scan_run']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_work_run']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['d_work_wait']) / 1e6 for x in rs]):.1f} | "
                f"{med([int(x['hwm_kib']) / 1024.0 for x in rs]):.1f} |"
            )
    return "\n".join(lines) + "\n"


def main() -> None:
    """Run main."""
    report = (
        "# Statistical Summary: `action-collective-regen-tour`\n\n"
        + analyze_census()
        + analyze_stage1()
        + analyze_stage2()
        + analyze_diag()
    )
    (RES / "SUMMARY.md").write_text(report, encoding="utf-8")
    print(report)


if __name__ == "__main__":
    main()
