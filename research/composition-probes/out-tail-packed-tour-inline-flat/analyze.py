"""Analyze Stage 1 screen, Stage 2 confirmation, and diag stage/memory dissections."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(path: Path) -> list[dict[str, str]]:
    """Read a TSV file into a list of dicts."""
    with path.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(vals: list[float]) -> float:
    """Return the median of a non-empty list of floats."""
    return statistics.median(vals)


def order_bounds(vals: list[float]) -> tuple[float, float]:
    """Return conservative order-statistic interval bounds."""
    s = sorted(vals)
    if len(s) >= 7:
        return s[1], s[-2]
    return s[0], s[-1]


def paired_summary(rows: list[dict[str, str]], title: str) -> str:
    """Compute paired CPU, wall, RSS, and retained capacity ratios against C and U."""
    by_route_round: dict[tuple[str, str], dict[str, dict[str, str]]] = defaultdict(dict)
    routes = []
    arms = []
    for r in rows:
        rt = r["route"]
        arm = r["arm"]
        if rt not in routes:
            routes.append(rt)
        if arm not in arms:
            arms.append(arm)
        by_route_round[(rt, r["round"])][arm] = r

    lines = [f"## {title}\n"]
    for rt in routes:
        rounds = sorted({r["round"] for r in rows if r["route"] == rt}, key=int)
        lines.append(f"### Route `{rt}` ({len(rounds)} balanced rounds)\n")
        lines.append(
            "| Arm | Med CPU ms | CPU/C [lo,hi] (wins) | CPU/U (wins) | Wall/C (wins) | RSS MiB | RSS/C | Peak Tour+Evac KiB | Peak Spell KiB | Tape KiB/blk | Evac KiB/blk |"
        )
        lines.append("|---|---:|---|---|---|---:|---:|---:|---:|---:|---:|")
        for arm in arms:
            arm_rows = [
                by_route_round[(rt, rd)][arm] for rd in rounds if arm in by_route_round[(rt, rd)]
            ]
            if not arm_rows:
                continue
            cpus = [float(x["proc_cpu_ms"]) for x in arm_rows]
            rss_mib = med([int(x["hwm_kib"]) / 1024.0 for x in arm_rows])
            tour_cap = max(int(x["peak_tour_cap"]) for x in arm_rows) / 1024.0
            spell_cap = max(int(x["peak_spelling_cap"]) for x in arm_rows) / 1024.0
            tours = int(arm_rows[0]["tours"])
            tape_kib = (int(arm_rows[0]["sum_tape_bytes"]) / 1024.0 / tours) if tours else 0.0
            evac_kib = (int(arm_rows[0]["sum_evac_bytes"]) / 1024.0 / tours) if tours else 0.0

            c_ratios, u_ratios, w_ratios, r_ratios = [], [], [], []
            for rd in rounds:
                g = by_route_round[(rt, rd)]
                if arm not in g:
                    continue
                if "C" in g:
                    c_ratios.append(float(g[arm]["proc_cpu_ms"]) / float(g["C"]["proc_cpu_ms"]))
                    w_ratios.append(float(g[arm]["wall_ms"]) / float(g["C"]["wall_ms"]))
                    r_ratios.append(int(g[arm]["hwm_kib"]) / int(g["C"]["hwm_kib"]))
                if "U" in g:
                    u_ratios.append(float(g[arm]["proc_cpu_ms"]) / float(g["U"]["proc_cpu_ms"]))

            c_lo, c_hi = order_bounds(c_ratios)
            c_wins = sum(1 for x in c_ratios if x < 1.0)
            u_wins = sum(1 for x in u_ratios if x < 1.0)
            w_wins = sum(1 for x in w_ratios if x < 1.0)
            lines.append(
                f"| `{arm}` | {med(cpus):.1f} | {med(c_ratios):.4f} [{c_lo:.4f},{c_hi:.4f}] ({c_wins}/{len(c_ratios)}) "
                f"| {med(u_ratios):.4f} ({u_wins}/{len(u_ratios)}) "
                f"| {med(w_ratios):.4f} ({w_wins}/{len(w_ratios)}) "
                f"| {rss_mib:.1f} | {med(r_ratios):.4f} | {tour_cap:.1f} | {spell_cap:.1f} "
                f"| {tape_kib:.1f} | {evac_kib:.1f} |"
            )
        lines.append("")
    return "\n".join(lines)


def diag_summary(rows: list[dict[str, str]]) -> str:
    """Summarize diagnostic stage timings and structural metrics on seq."""
    by_arm: dict[str, list[dict[str, str]]] = defaultdict(list)
    arms = []
    for r in rows:
        if r["route"] != "seq":
            continue
        a = r["arm"]
        if a not in arms:
            arms.append(a)
        by_arm[a].append(r)

    lines = ["## Stage & Structural Dissection (`seq`, Wikidata x4 medians)\n"]
    lines.append(
        "| Arm | CPU ms | Main run ms | Induce ms | Wire ms | Walk ms | Phase1 ms | Phase2 ms | Evac ms | Max codes | Mean codes | Max spell KiB | Peak live KiB/blk | Top256 hit% |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for a in arms:
        rs = by_arm[a]
        tours = int(rs[0]["tours"])
        calls = int(rs[0]["calls"])
        top256 = int(rs[0]["sum_top256_visits"])
        all_v = int(rs[0]["sum_all_visits"])
        hit_pct = (100.0 * top256 / all_v) if all_v > 0 else 0.0
        peak_live = (int(rs[0]["sum_peak_live_bytes"]) / 1024.0 / tours) if tours else 0.0
        lines.append(
            f"| `{a}` | {med([float(x['proc_cpu_ms']) for x in rs]):.1f} "
            f"| {med([int(x['main_run_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['induce_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['wire_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['walk_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['phase1_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['phase2_ns']) / 1e6 for x in rs]):.1f} "
            f"| {med([int(x['evac_ns']) / 1e6 for x in rs]):.1f} "
            f"| {int(rs[0]['max_codes'])} "
            f"| {int(rs[0]['sum_codes']) / calls:.1f} "
            f"| {int(rs[0]['max_spelling']) / 1024.0:.1f} "
            f"| {peak_live:.1f} "
            f"| {hit_pct:.1f}% |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    """Print and optionally save formatted summaries for diag, screen, and confirmation TSVs."""
    out = []
    if (RES / "diag.tsv").exists():
        out.append(diag_summary(load_tsv(RES / "diag.tsv")))
    if (RES / "stage1_screen.tsv").exists():
        out.append(paired_summary(load_tsv(RES / "stage1_screen.tsv"), "Stage 1 Paired Screen"))
    if (RES / "stage2_confirm.tsv").exists():
        out.append(paired_summary(load_tsv(RES / "stage2_confirm.tsv"), "Stage 2 Confirmation"))
    text = "\n".join(out)
    print(text)
    if "--save" in sys.argv:
        (RES / "SUMMARY.md").write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
