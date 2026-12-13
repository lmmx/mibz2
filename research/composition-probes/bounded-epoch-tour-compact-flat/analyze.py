"""Statistical analysis and markdown report generator for bounded-epoch-tour-compact-flat."""

import csv
import statistics
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RESULTS = HERE / "results"


def load_tsv(path: Path) -> list[dict[str, str]]:
    """Load tab-separated rows from `path`."""
    with path.open("r", encoding="utf-8") as fh:
        return list(csv.DictReader(fh, delimiter="\t"))


def med(vals: list[float]) -> float:
    """Return the median of `vals`."""
    return statistics.median(vals)


def paired_ratio(
    by_round: dict[int, dict[str, dict[str, str]]], arm: str, ref: str, field: str
) -> tuple[float, float, float, int, int]:
    """Return `(median_ratio, min_or_lo, max_or_hi, wins, total)` for `arm / ref`."""
    ratios: list[float] = []
    wins = 0
    for r in sorted(by_round):
        row_a = by_round[r].get(arm)
        row_b = by_round[r].get(ref)
        if not row_a or not row_b:
            continue
        va = float(row_a[field])
        vb = float(row_b[field])
        if vb <= 0:
            continue
        ratios.append(va / vb)
        if va < vb:
            wins += 1
    if not ratios:
        return (0.0, 0.0, 0.0, 0, 0)
    ratios.sort()
    lo = ratios[1] if len(ratios) >= 5 else ratios[0]
    hi = ratios[-2] if len(ratios) >= 5 else ratios[-1]
    return (statistics.median(ratios), lo, hi, wins, len(ratios))


def analyze_observations(path: Path) -> str:
    """Compute paired CPU, RSS, wall, and capacity summary tables from `path`."""
    rows = load_tsv(path)
    by_route: dict[str, dict[int, dict[str, dict[str, str]]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    arms_order: list[str] = []
    routes_order: list[str] = []
    for row in rows:
        rt = row["route"]
        arm = row["arm"]
        rd = int(row["round"])
        if rt not in routes_order:
            routes_order.append(rt)
        if arm not in arms_order:
            arms_order.append(arm)
        by_route[rt][rd][arm] = row

    lines: list[str] = []
    lines.append(f"# Summary Analysis (`{path.name}`, {len(rows)} observations)\n")

    # 1. Process CPU (`ru_cpu_ms`) paired vs unmodified stock `S`
    lines.append(
        "## 1. Paired Process CPU (`ru_cpu_ms`, steal-immune `os.wait4`) vs Unmodified Stock `S`\n"
    )
    cand_arms = [a for a in arms_order if a != "S"]
    hdr = "| Route | `S` med ms | " + " | ".join(f"`{a}/S` (wins)" for a in cand_arms) + " |"
    sep = "|---|---:|" + "|".join("---:" for _ in cand_arms) + "|"
    lines.append(hdr)
    lines.append(sep)
    for rt in routes_order:
        s_vals = [
            float(by_route[rt][r]["S"]["ru_cpu_ms"])
            for r in sorted(by_route[rt])
            if "S" in by_route[rt][r]
        ]
        s_med = med(s_vals) if s_vals else 0.0
        cells = [f"{rt}", f"{s_med:.1f}"]
        for a in cand_arms:
            m, lo, hi, w, n = paired_ratio(by_route[rt], a, "S", "ru_cpu_ms")
            cells.append(f"{m:.4f} ({w}/{n})")
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")

    # 2. Timed-pass CPU ticks (`ticks`) paired vs `S`
    lines.append("## 2. Paired Timed-Pass CPU Ticks (`utime+stime`) vs Unmodified Stock `S`\n")
    lines.append(hdr)
    lines.append(sep)
    for rt in routes_order:
        s_vals = [
            float(by_route[rt][r]["S"]["ticks"])
            for r in sorted(by_route[rt])
            if "S" in by_route[rt][r]
        ]
        s_med = med(s_vals) if s_vals else 0.0
        cells = [f"{rt}", f"{s_med:.0f}"]
        for a in cand_arms:
            m, lo, hi, w, n = paired_ratio(by_route[rt], a, "S", "ticks")
            cells.append(f"{m:.4f} ({w}/{n})")
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")

    # 3. Peak RSS (`hwm_kib`) paired vs `S`
    lines.append("## 3. Peak RSS (`VmHWM`) Ratio vs Unmodified Stock `S`\n")
    hdr_rss = "| Route | `S` MiB | " + " | ".join(f"`{a}/S` RSS" for a in cand_arms) + " |"
    lines.append(hdr_rss)
    lines.append(sep)
    for rt in routes_order:
        s_vals = [
            float(by_route[rt][r]["S"]["hwm_kib"]) / 1024.0
            for r in sorted(by_route[rt])
            if "S" in by_route[rt][r]
        ]
        s_med = med(s_vals) if s_vals else 0.0
        cells = [f"{rt}", f"{s_med:.1f}"]
        for a in cand_arms:
            m, lo, hi, w, n = paired_ratio(by_route[rt], a, "S", "hwm_kib")
            cells.append(f"{m:.4f}")
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")

    # 4. Paired Wall Time vs `S`
    lines.append("## 4. Paired Wall Time (`wall_ms`) vs Unmodified Stock `S`\n")
    lines.append(hdr)
    lines.append(sep)
    for rt in routes_order:
        s_vals = [
            float(by_route[rt][r]["S"]["wall_ms"])
            for r in sorted(by_route[rt])
            if "S" in by_route[rt][r]
        ]
        s_med = med(s_vals) if s_vals else 0.0
        cells = [f"{rt}", f"{s_med:.1f}"]
        for a in cand_arms:
            m, lo, hi, w, n = paired_ratio(by_route[rt], a, "S", "wall_ms")
            cells.append(f"{m:.4f} ({w}/{n})")
        lines.append("| " + " | ".join(cells) + " |")
    lines.append("")

    # 5. Per-worker retained capacities & tape traffic (from `seq` or max across all routes)
    lines.append("## 5. Per-Worker Retained Scratch Capacities & Tour Tape Traffic (Wikidata ×4)\n")
    lines.append(
        "| Arm | Tour Cap (KiB) | Spelling Cap (KiB) | Flat Scratch Cap (KiB) | Inline16 Cap (KiB) | Edges Cap (KiB) | Tape Written (MiB/pass) |"
    )
    lines.append("|---|---:|---:|---:|---:|---:|---:|")
    for a in cand_arms:
        a_rows = [r for r in rows if r["arm"] == a]
        if not a_rows:
            continue
        tcap = max(int(r["tour_cap"]) for r in a_rows) / 1024.0
        scap = max(int(r["spell_cap"]) for r in a_rows) / 1024.0
        fcap = max(int(r["flat_cap"]) for r in a_rows) / 1024.0
        icap = max(int(r["inline_cap"]) for r in a_rows) / 1024.0
        ecap = max(int(r["edges_cap"]) for r in a_rows) / 1024.0
        tape = med([int(r["tape_bytes"]) for r in a_rows]) / (1024.0 * 1024.0)
        lines.append(
            f"| `{a}` | {tcap:.1f} | {scap:.1f} | {fcap:.1f} | {icap:.1f} | {ecap:.1f} | {tape:.2f} |"
        )
    lines.append("")
    return "\n".join(lines)


def analyze_diag(path: Path) -> str:
    """Summarize stage timings, dictionary census, and per-thread schedstat from `path`."""
    rows = load_tsv(path)
    by_rt_arm: dict[tuple[str, str], list[dict[str, str]]] = defaultdict(list)
    order: list[tuple[str, str]] = []
    for r in rows:
        k = (r["route"], r["arm"])
        if k not in order:
            order.append(k)
        by_rt_arm[k].append(r)

    lines: list[str] = [
        "## 6. Stage Dissection, Dictionary Audit & Per-Thread `schedstat` (`diag.tsv`)\n"
    ]
    lines.append(
        "| Route | Arm | CPU ms | Main ms | Scan ms | Work ms | Induce ms | Wire ms | Walk ms | Max Codes | Mean Codes | Mean Long | Max Spell KiB | Mean Spell KiB | `<128`% | `<224`% |"
    )
    lines.append("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for rt, arm in order:
        rs = by_rt_arm[(rt, arm)]
        cpu = med([float(x["ru_cpu_ms"]) for x in rs])
        main_ms = med([int(x["main_run_ns"]) for x in rs]) / 1e6
        scan_ms = med([int(x["scan_run_ns"]) for x in rs]) / 1e6
        work_ms = med([int(x["work_run_ns"]) for x in rs]) / 1e6
        ind_ms = med([int(x["induce_ns"]) for x in rs]) / 1e6
        wire_ms = med([int(x["wire_ns"]) for x in rs]) / 1e6
        walk_ms = med([int(x["walk_ns"]) for x in rs]) / 1e6
        mc = int(med([int(x["max_codes"]) for x in rs]))
        sc = med([int(x["sum_codes"]) for x in rs]) / 932.0
        sl = med([int(x["sum_long"]) for x in rs]) / 932.0
        msu = med([int(x["max_spell_used"]) for x in rs]) / 1024.0
        ssu = med([int(x["sum_spell_used"]) for x in rs]) / (932.0 * 1024.0)
        v128 = med([int(x["v_lt128"]) for x in rs])
        v224 = med([int(x["v_lt224"]) for x in rs])
        v256 = med([int(x["v_lt256"]) for x in rs])
        vge = med([int(x["v_ge256"]) for x in rs])
        tot = max(1.0, v128 + v224 + v256 + vge)
        p128 = 100.0 * v128 / tot
        p224 = 100.0 * (v128 + v224) / tot
        lines.append(
            f"| {rt} | `{arm}` | {cpu:.1f} | {main_ms:.1f} | {scan_ms:.1f} | {work_ms:.1f} | "
            f"{ind_ms:.1f} | {wire_ms:.1f} | {walk_ms:.1f} | {mc} | {sc:.1f} | {sl:.1f} | "
            f"{msu:.1f} | {ssu:.1f} | {p128:.1f}% | {p224:.1f}% |"
        )
    lines.append("")
    return "\n".join(lines)


def main() -> None:
    """Print and save markdown analysis tables for experimental results."""
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else RESULTS / "observations.tsv"
    out = analyze_observations(target)
    diag_path = RESULTS / "diag.tsv"
    if diag_path.exists():
        out += "\n" + analyze_diag(diag_path)
    print(out)
    if target.name == "observations.tsv":
        (RESULTS / "SUMMARY.md").write_text(out, encoding="utf-8")


if __name__ == "__main__":
    main()
