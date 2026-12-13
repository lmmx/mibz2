"""Analyze Stage 1 census/screen and Stage 2 paired confirmation results."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def read_tsv(path: Path) -> list[dict]:
    """Load a TSV file into a list of dicts."""
    if not path.exists():
        return []
    with path.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def med(xs: list[float]) -> float:
    """Return median of a non-empty list."""
    return statistics.median(xs)


def fmt_stage1() -> str:
    """Produce markdown summary tables for Stage 1 diag census and seq x4 screen."""
    diag = read_tsv(RES / "stage1_diag.tsv")
    screen = read_tsv(RES / "stage1_screen.tsv")
    lines = ["# Stage 1: Structural Census & `seq` x4 Screen\n"]

    if diag:
        by_mode = defaultdict(list)
        for r in diag:
            by_mode[r["mode"]].append(r)
        lines.append("## 1a. Dictionary, Spill & Stage Dissection (`seq` x1, 233 Open blocks, medians of 3 reps)\n")
        lines.append(
            "| Mode | CPU ms | Induce ms | Wire ms | Walk ms | Mean codes | Max codes | LONG codes | Live spell KiB | Spell cap KiB | Scratch cap KiB | Tour cap KiB | Spilled segs | Spilled visits % | Drains | Tape R+W MiB |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for m, rows in by_mode.items():
            calls = max(1, int(rows[0]["calls"]))
            visits = max(1, int(rows[0]["visits"]))
            mean_codes = int(rows[0]["d_sum_codes"]) / calls if m != "U" else 0.0
            live_spell = int(rows[0]["d_sum_spell_live"]) / calls / 1024.0 if m != "U" else 0.0
            spilled_segs = int(rows[0]["spilled_segs"])
            spilled_pct = 100.0 * int(rows[0]["spilled_visits"]) / visits if visits > 1 else 0.0
            tape_mib = (int(rows[0]["tape_written"]) + int(rows[0]["tape_read"])) * 2.0 / (1024 * 1024)
            lines.append(
                f"| `{m}` | {med([int(x['cpu_us'])/1000 for x in rows]):.1f} "
                f"| {med([float(x['d_induce_ms']) for x in rows]):.1f} "
                f"| {med([float(x['d_wire_ms']) for x in rows]):.1f} "
                f"| {med([float(x['d_walk_ms']) for x in rows]):.1f} "
                f"| {mean_codes:.1f} | {rows[0]['d_max_codes']} | {rows[0]['d_sum_long_codes']} "
                f"| {live_spell:.1f} | {int(rows[0]['peak_spelling_cap'])//1024} "
                f"| {int(rows[0]['peak_scratch_cap'])//1024} | {int(rows[0]['peak_tour_cap'])//1024} "
                f"| {spilled_segs} | {spilled_pct:.1f}% | {rows[0]['frontier_drains']} | {tape_mib:.2f} |"
            )
        lines.append("")

    if screen:
        by_rm = defaultdict(dict)
        modes_order = []
        for r in screen:
            by_rm[int(r["round"])][r["mode"]] = r
            if r["mode"] not in modes_order:
                modes_order.append(r["mode"])
        rounds = sorted(by_rm)
        lines.append(f"## 1b. Paired `seq` x4 Screen (clean timed binaries, {len(rounds)} balanced rounds)\n")
        lines.append(
            "| Mode | CPU ms | CPU / U (wins) | CPU / C | CPU / FT | HWM MiB | HWM / U | Tour cap KiB | Spell+Scratch KiB | Tape R+W MiB |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for m in modes_order:
            cpus = [int(by_rm[r][m]["cpu_us"]) / 1000.0 for r in rounds if m in by_rm[r]]
            r_u = [int(by_rm[r][m]["cpu_us"]) / int(by_rm[r]["U"]["cpu_us"]) for r in rounds if m in by_rm[r] and "U" in by_rm[r]]
            r_c = [int(by_rm[r][m]["cpu_us"]) / int(by_rm[r]["C"]["cpu_us"]) for r in rounds if m in by_rm[r] and "C" in by_rm[r]]
            r_ft = [int(by_rm[r][m]["cpu_us"]) / int(by_rm[r]["FT"]["cpu_us"]) for r in rounds if m in by_rm[r] and "FT" in by_rm[r]]
            hwms = [int(by_rm[r][m]["hwm_kib"]) / 1024.0 for r in rounds if m in by_rm[r]]
            hwm_u = [int(by_rm[r][m]["hwm_kib"]) / int(by_rm[r]["U"]["hwm_kib"]) for r in rounds if m in by_rm[r] and "U" in by_rm[r]]
            wins_u = sum(1 for x in r_u if x < 1.0)
            rep = by_rm[rounds[-1]][m]
            tape_mib = (int(rep["tape_written"]) + int(rep["tape_read"])) * 2.0 / (1024 * 1024)
            sp_sc = (int(rep["peak_spelling_cap"]) + int(rep["peak_scratch_cap"])) // 1024
            lines.append(
                f"| `{m}` | {med(cpus):.1f} | {med(r_u):.4f} ({wins_u}/{len(r_u)}) "
                f"| {med(r_c):.4f} | {med(r_ft):.4f} | {med(hwms):.1f} | {med(hwm_u):.4f} "
                f"| {int(rep['peak_tour_cap'])//1024} | {sp_sc} | {tape_mib:.2f} |"
            )
        lines.append("")
    return "\n".join(lines)


def fmt_stage2() -> str:
    """Produce markdown summary tables for Stage 2 paired confirmation and trace."""
    obs = read_tsv(RES / "stage2_confirm.tsv")
    tr = read_tsv(RES / "stage2_trace.tsv")
    lines = ["# Stage 2: Paired Public-Decoder & Pooled Confirmation (Wikidata x4)\n"]
    if obs:
        routes = []
        modes = []
        grid = defaultdict(lambda: defaultdict(dict))
        for r in obs:
            rt = r["route"]
            md = r["mode"]
            rn = int(r["round"])
            grid[rt][rn][md] = r
            if rt not in routes:
                routes.append(rt)
            if md not in modes:
                modes.append(md)

        for rt in routes:
            rounds = sorted(grid[rt])
            lines.append(f"## Route `{rt}` ({len(rounds)} paired rounds)\n")
            lines.append(
                "| Mode | CPU ms | CPU / U (wins) | CPU / C | CPU / FT | HWM MiB | HWM / U | minflt | Tour cap KiB | Tape R+W MiB | Spill % |"
            )
            lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
            for m in modes:
                rs = [rn for rn in rounds if m in grid[rt][rn]]
                if not rs:
                    continue
                cpus = [int(grid[rt][rn][m]["cpu_us"]) / 1000.0 for rn in rs]
                r_u = [int(grid[rt][rn][m]["cpu_us"]) / int(grid[rt][rn]["U"]["cpu_us"]) for rn in rs if "U" in grid[rt][rn]]
                r_c = [int(grid[rt][rn][m]["cpu_us"]) / int(grid[rt][rn]["C"]["cpu_us"]) for rn in rs if "C" in grid[rt][rn]]
                r_ft = [int(grid[rt][rn][m]["cpu_us"]) / int(grid[rt][rn]["FT"]["cpu_us"]) for rn in rs if "FT" in grid[rt][rn]]
                hwms = [int(grid[rt][rn][m]["hwm_kib"]) / 1024.0 for rn in rs]
                hwm_u = [int(grid[rt][rn][m]["hwm_kib"]) / int(grid[rt][rn]["U"]["hwm_kib"]) for rn in rs if "U" in grid[rt][rn]]
                flts = [int(grid[rt][rn][m]["ru_minflt"]) for rn in rs]
                wins_u = sum(1 for x in r_u if x < 1.0)
                rep = grid[rt][rs[-1]][m]
                tape_mib = (int(rep["tape_written"]) + int(rep["tape_read"])) * 2.0 / (1024 * 1024)
                vis = max(1, int(rep["visits"]))
                sp_pct = 100.0 * int(rep["spilled_visits"]) / vis if vis > 1 else 0.0
                lines.append(
                    f"| `{m}` | {med(cpus):.1f} | {med(r_u):.4f} ({wins_u}/{len(r_u)}) "
                    f"| {med(r_c):.4f} | {med(r_ft):.4f} | {med(hwms):.1f} | {med(hwm_u):.4f} "
                    f"| {int(med(flts))} | {int(rep['peak_tour_cap'])//1024} | {tape_mib:.1f} | {sp_pct:.1f}% |"
                )
            lines.append("")

    if tr:
        lines.append("## Per-Thread `schedstat` Attribution (Traced Build)\n")
        by_rm = defaultdict(list)
        for r in tr:
            by_rm[(r["route"], r["mode"])].append(r)
        lines.append("| Route | Mode | Scan run ms | Scan wait ms | Work run ms | Work wait ms | W* = Work/Scan | Magic run ms |")
        lines.append("|---|---|---:|---:|---:|---:|---:|---:|")
        for (rt, md), rows in by_rm.items():
            sr = med([float(x["d_scan_run_ms"]) for x in rows])
            sw = med([float(x["d_scan_wait_ms"]) for x in rows])
            wr = med([float(x["d_work_run_ms"]) for x in rows])
            ww = med([float(x["d_work_wait_ms"]) for x in rows])
            mr = med([float(x["d_magic_run_ms"]) for x in rows])
            wstar = f"{wr / sr:.2f}" if sr > 1.0 else "N/A"
            lines.append(f"| `{rt}` | `{md}` | {sr:.1f} | {sw:.1f} | {wr:.1f} | {ww:.1f} | {wstar} | {mr:.1f} |")
        lines.append("")
    return "\n".join(lines)


def main() -> None:
    """Write `results/SUMMARY.md` and print it."""
    text = fmt_stage1() + "\n" + fmt_stage2()
    (RES / "SUMMARY.md").write_text(text, encoding="utf-8")
    print(text)


if __name__ == "__main__":
    main()
