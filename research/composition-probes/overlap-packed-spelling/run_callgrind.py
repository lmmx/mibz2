#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind runner for overlap-packed-spelling.
Runs both Comet Lake private L2 (256 KiB) and 8W-slice L3 (2 MiB) cache geometries.
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path


def parse_cg_summary(out_path: Path, focus_patterns: list[str]) -> dict[str, int]:
    """Parse callgrind_annotate --inclusive=yes output for total and focused function stats."""
    res = subprocess.run(
        ["callgrind_annotate", "--inclusive=yes", "--threshold=99.9", str(out_path)],
        check=True,
        capture_output=True,
        text=True,
    )
    lines = res.stdout.splitlines()
    events = []
    totals = {}
    focus = {}
    for line in lines:
        if line.startswith("Ir "):
            events = line.split()
        elif "PROGRAM TOTALS" in line and events:
            nums = [int(tok.replace(",", "")) for tok in re.findall(r"[\d,]+", line.split("PROGRAM TOTALS")[0])]
            for k, v in zip(events, nums):
                totals[k] = v
        elif events:
            for pat in focus_patterns:
                if pat in line and pat not in focus:
                    prefix = line.split(pat)[0]
                    # Grab the leading columns matching len(events)
                    nums = [int(tok.replace(",", "")) for tok in re.findall(r"(?<![A-Za-z0-9_.])[\d,]+(?=\s|\()", line)]
                    if len(nums) >= len(events):
                        focus[pat] = dict(zip(events, nums[: len(events)]))
    return {"totals": totals, "focus": focus}


def run_one(bin_path: Path, args: list[str], ll_spec: str, focus_patterns: list[str]) -> dict:
    with tempfile.NamedTemporaryFile(suffix=".cg", delete=False) as tf:
        cg_file = Path(tf.name)
    try:
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--I1=32768,8,64",
            "--D1=32768,8,64",
            f"--LL={ll_spec}",
            f"--callgrind-out-file={cg_file}",
            str(bin_path),
            *args,
        ]
        p = subprocess.run(cmd, check=True, capture_output=True, text=True)
        parsed = parse_cg_summary(cg_file, focus_patterns)
        parsed["stdout"] = p.stdout.strip()
        return parsed
    finally:
        cg_file.unlink(missing_ok=True)


def main() -> None:
    bin_path = Path(sys.argv[1])
    mode = sys.argv[2]  # oracle | paid
    bz2_path = sys.argv[3]
    split = sys.argv[4]
    out_tsv = Path(sys.argv[5])

    rows = []
    if mode == "oracle":
        arms = [
            ("open1", "c0_flat"),
            ("open1", "a1_freq"),
            ("open1", "p1_dag"),
            ("open1", "p2_super"),
            ("open1", "p3_hottier"),
            ("open1", "p4_unified"),
            ("open2_4", "c0_flat"),
            ("open2_4", "a1_freq"),
            ("open2_4", "p1_dag"),
            ("open2_4", "p2_super"),
            ("open2_4", "p3_hottier"),
            ("open2_4", "p4_unified"),
        ]
        for cache_name, ll_spec in [("L2_256K", "262144,8,64"), ("L3_2M", "2097152,16,64")]:
            for reg, arm in arms:
                res = run_one(
                    bin_path,
                    ["cg-oracle", bz2_path, split, reg, arm],
                    ll_spec,
                    ["run_oracle_pass"],
                )
                f = res["focus"].get("run_oracle_pass", {})
                t = res["totals"]
                # Parse spell_B and desc_B from stdout
                m_sp = re.search(r"spell_B=(\d+)", res["stdout"])
                m_ds = re.search(r"desc_B=(\d+)", res["stdout"])
                sp = int(m_sp.group(1)) if m_sp else 0
                ds = int(m_ds.group(1)) if m_ds else 0
                row = (
                    f"{cache_name}\t{reg}:{arm}\t{f.get('Ir',0)}\t{f.get('Dr',0)}\t{f.get('Dw',0)}\t"
                    f"{f.get('D1mr',0)}\t{f.get('D1mw',0)}\t{f.get('DLmr',0)}\t{f.get('DLmw',0)}\t"
                    f"{t.get('Ir',0)}\t{sp}\t{ds}"
                )
                print(row, flush=True)
                rows.append(row)
        out_tsv.write_text(
            "cache\tarm\twalk_Ir\twalk_Dr\twalk_Dw\twalk_D1mr\twalk_D1mw\twalk_DLmr\twalk_DLmw\tprog_Ir\tspell_B\tdesc_B\n"
            + "\n".join(rows)
            + "\n"
        )
    elif mode == "paid":
        for cache_name, ll_spec in [("L2_256K", "262144,8,64"), ("L3_2M", "2097152,16,64")]:
            for arm in ["o1_c0", "o1_dag"]:
                res = run_one(
                    bin_path,
                    ["cg-paid", bz2_path, split, arm],
                    ll_spec,
                    ["cmd_callgrind_paid", "build_c0", "build_dag_online", "walk_4lane"],
                )
                p = res["focus"].get("cmd_callgrind_paid", {})
                b = res["focus"].get("build_dag_online" if arm == "o1_dag" else "build_c0", {})
                w = res["focus"].get("walk_4lane", {})
                m_sp = re.search(r"spell_B=(\d+)", res["stdout"])
                sp = int(m_sp.group(1)) if m_sp else 0
                row = (
                    f"{cache_name}\t{arm}\t{p.get('Ir',0)}\t{p.get('D1mr',0)}\t{p.get('DLmr',0)}\t{p.get('DLmw',0)}\t"
                    f"{b.get('Ir',0)}\t{b.get('DLmr',0)}\t{b.get('DLmw',0)}\t"
                    f"{w.get('Ir',0)}\t{w.get('DLmr',0)}\t{sp}"
                )
                print(row, flush=True)
                rows.append(row)
        out_tsv.write_text(
            "cache\tarm\ttot_Ir\ttot_D1mr\ttot_DLmr\ttot_DLmw\tbld_Ir\tbld_DLmr\tbld_DLmw\twlk_Ir\twlk_DLmr\tspell_B\n"
            + "\n".join(rows)
            + "\n"
        )
    else:
        sys.exit(f"unknown mode {mode}")


if __name__ == "__main__":
    main()
