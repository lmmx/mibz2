#!/usr/bin/env python3
"""Parse Callgrind annotate outputs and compute exact T120 screen metrics."""

import csv
import re
import subprocess
import sys
from pathlib import Path

LINE_RE = re.compile(
    r"^\s*([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r"([\d,]+)\s+\([^)]+\)\s+"
    r".*piece_ir\.cpp:(\S+)"
)


def parse_cg(out_path: Path) -> dict[str, dict[str, int]]:
    """Run callgrind_annotate and parse inclusive event totals per function."""
    txt = subprocess.check_output(
        ["callgrind_annotate", "--inclusive=yes", "--auto=no", "--threshold=99", str(out_path)],
        text=True,
    )
    rows: dict[str, dict[str, int]] = {}
    keys = ["Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw"]
    for line in txt.splitlines():
        m = LINE_RE.match(line)
        if not m:
            continue
        fn = m.group(10)
        vals = {k: int(m.group(i + 1).replace(",", "")) for i, k in enumerate(keys)}
        rows[fn] = vals
    return rows


def build_table(run_cg: Path, walk_cg: Path, visits: int, out_csv: Path) -> None:
    """Compute per-arm Callgrind metrics and write a summary CSV."""
    R = parse_cg(run_cg)
    W = parse_cg(walk_cg)

    # In --arm all --walk-only, kernel_piece_ip and kernel_piece_h7 are each called twice
    # (once for scalar arm, once for avx2 arm).
    def walk_row(fn: str, divisor: int = 1) -> dict[str, int]:
        return {k: v // divisor for k, v in W[fn].items()}

    plain = R["kernel_plain"]
    plain_dl_tot = plain["DLmr"] + plain["DLmw"]

    arms = [
        ("plain", None, "kernel_plain", "kernel_plain", 1),
        ("header7", "form_header7", "run_header7", "kernel_header7", 1),
        ("piece_sep", "form_piece_sep", "run_piece_sep", "kernel_piece_sep", 1),
        ("piece_ip_scalar", "form_piece_ip", "run_piece_ip", "kernel_piece_ip", 2),
        ("piece_ip_avx2", "form_piece_ip_avx2", "run_piece_ip_avx2", "kernel_piece_ip", 2),
        ("piece_inter_scalar", "form_piece_inter", "run_piece_inter", "kernel_piece_inter", 1),
        ("piece_h7_scalar", "form_piece_h7", "run_piece_h7", "kernel_piece_h7", 2),
        ("piece_h7_avx2", "form_piece_h7_avx2", "run_piece_h7_avx2", "kernel_piece_h7", 2),
    ]

    fieldnames = [
        "arm",
        "visits",
        "form_Ir",
        "form_Ir_per_entry",
        "walk_cold_Ir",
        "walk_Ir_per_visit",
        "total_Ir",
        "delta_Ir",
        "form_DLmr",
        "form_DLmw",
        "walk_cold_D1mr",
        "walk_cold_DLmr",
        "walk_cold_DLmr_saved",
        "walk_cold_Ir_per_DLmr",
        "total_DLmr",
        "total_DLmw",
        "total_DL",
        "delta_DLmr_saved",
        "delta_DL_saved",
        "total_Ir_per_DLmr",
        "total_Ir_per_DL",
    ]

    out_csv.parent.mkdir(parents=True, exist_ok=True)
    with out_csv.open("w", newline="") as f:
        wr = csv.DictWriter(f, fieldnames=fieldnames)
        wr.writeheader()
        for name, form_fn, run_fn, walk_fn, div in arms:
            tot = R[run_fn]
            form = R[form_fn] if form_fn else {k: 0 for k in plain}
            wc = walk_row(walk_fn, div)

            d_ir = tot["Ir"] - plain["Ir"]
            d_dlmr = plain["DLmr"] - tot["DLmr"]
            tot_dl = tot["DLmr"] + tot["DLmw"]
            d_dl = plain_dl_tot - tot_dl

            wc_d_ir = wc["Ir"] - plain["Ir"]
            wc_d_dlmr = plain["DLmr"] - wc["DLmr"]

            row = {
                "arm": name,
                "visits": visits,
                "form_Ir": form["Ir"],
                "form_Ir_per_entry": f"{form['Ir'] / visits:.2f}",
                "walk_cold_Ir": wc["Ir"],
                "walk_Ir_per_visit": f"{wc['Ir'] / visits:.2f}",
                "total_Ir": tot["Ir"],
                "delta_Ir": d_ir,
                "form_DLmr": form["DLmr"],
                "form_DLmw": form["DLmw"],
                "walk_cold_D1mr": wc["D1mr"],
                "walk_cold_DLmr": wc["DLmr"],
                "walk_cold_DLmr_saved": wc_d_dlmr,
                "walk_cold_Ir_per_DLmr": f"{wc_d_ir / wc_d_dlmr:.2f}" if wc_d_dlmr > 0 else "N/A",
                "total_DLmr": tot["DLmr"],
                "total_DLmw": tot["DLmw"],
                "total_DL": tot_dl,
                "delta_DLmr_saved": d_dlmr,
                "delta_DL_saved": d_dl,
                "total_Ir_per_DLmr": f"{d_ir / d_dlmr:.2f}" if d_dlmr > 0 else "N/A",
                "total_Ir_per_DL": f"{d_ir / d_dl:.2f}" if d_dl > 0 else "N/A",
            }
            wr.writerow(row)
            print(
                f"{name:18s} form={form['Ir'] / visits:5.2f} Ir/e  walk={wc['Ir'] / visits:5.2f} Ir/v  "
                f"dIr={d_ir:+12,d}  DLmr={tot['DLmr']:10,d} (saved {d_dlmr:+9,d}, {row['total_Ir_per_DLmr']:>6s} Ir/m)  "
                f"DLtot={tot_dl:10,d} (saved {d_dl:+9,d}, {row['total_Ir_per_DL']:>6s} Ir/m)  "
                f"walk_only={row['walk_cold_Ir_per_DLmr']:>6s}"
            )


def main() -> None:
    """Parse 233-block and 6-block Callgrind outputs into CSV tables."""
    scratch = Path(sys.argv[1])
    out_dir = Path(sys.argv[2])
    print("=== 233 Wikidata blocks (m=26,567,581) ===")
    build_table(
        scratch / "cg233_run.out",
        scratch / "cg233_walk.out",
        26_567_581,
        out_dir / "callgrind_233.csv",
    )
    print("\n=== 6 Admitted blocks (m=895,391) ===")
    build_table(
        scratch / "cg6_run.out",
        scratch / "cg6_walk.out",
        895_391,
        out_dir / "callgrind_6.csv",
    )


if __name__ == "__main__":
    main()
