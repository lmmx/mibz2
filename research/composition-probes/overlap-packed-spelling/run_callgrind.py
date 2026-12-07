#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind runner for overlap-packed-spelling.
Uses --collect-atstart=no --toggle-collect=*run_oracle_pass* to isolate the exact
4-lane consumer walk at both Comet Lake private L2 (256 KiB) and 8W-slice L3 (2 MiB).
"""

import re
import subprocess
import sys
import tempfile
from pathlib import Path


def run_isolated(bin_path: Path, args: list[str], ll_spec: str, toggle: str) -> dict:
    with tempfile.NamedTemporaryFile(suffix=".cg", delete=False) as tf:
        cg_file = Path(tf.name)
    try:
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--collect-atstart=no",
            f"--toggle-collect={toggle}",
            "--I1=32768,8,64",
            "--D1=32768,8,64",
            f"--LL={ll_spec}",
            f"--callgrind-out-file={cg_file}",
            str(bin_path),
            *args,
        ]
        p = subprocess.run(cmd, check=True, capture_output=True, text=True)
        events: list[str] = []
        vals: list[int] = []
        for line in p.stderr.splitlines():
            if "Events    :" in line:
                events = line.split("Events    :")[1].strip().split()
            elif "Collected :" in line:
                vals = [int(x) for x in line.split("Collected :")[1].strip().split()]
        out = dict(zip(events, vals))
        out["stdout"] = p.stdout.strip()
        return out
    finally:
        cg_file.unlink(missing_ok=True)


def main() -> None:
    bin_path = Path(sys.argv[1])
    bz2_path = sys.argv[2]
    split = sys.argv[3]
    out_tsv = Path(sys.argv[4])

    arms = [
        ("open1", "c0_flat"),
        ("open1", "p2_super"),
        ("open1", "p4_unified"),
        ("open2_8", "c0_flat"),
        ("open2_8", "p2_super"),
        ("open2_4", "c0_flat"),
        ("open2_4", "a1_freq"),
        ("open2_4", "p2_super"),
        ("open2_4", "p3_hottier"),
        ("open2_4", "p4_unified"),
    ]
    rows = []
    hdr = "cache\tarm\twalk_Ir\twalk_Dr\twalk_Dw\twalk_D1mr\twalk_D1mw\twalk_DLmr\twalk_DLmw\tspell_B\tdesc_B"
    print(hdr, flush=True)
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp = Path(tmpdir)
        fixtures: list[tuple[str, str, Path]] = []
        for reg, arm in arms:
            fix = tmp / f"{reg}_{arm}.bin"
            subprocess.run(
                [str(bin_path), "cg-dump", bz2_path, split, reg, arm, str(fix)],
                check=True,
                capture_output=True,
                text=True,
            )
            fixtures.append((reg, arm, fix))

        for cache_name, ll_spec in [("L2_256K", "262144,8,64"), ("L3_2M", "2097152,16,64")]:
            for reg, arm, fix in fixtures:
                res = run_isolated(
                    bin_path,
                    ["cg-run", str(fix)],
                    ll_spec,
                    "*run_oracle_pass*",
                )
                m_sp = re.search(r"spell_B=(\d+)", res["stdout"])
                m_ds = re.search(r"desc_B=(\d+)", res["stdout"])
                sp = int(m_sp.group(1)) if m_sp else 0
                ds = int(m_ds.group(1)) if m_ds else 0
                row = (
                    f"{cache_name}\t{reg}:{arm}\t{res.get('Ir',0)}\t{res.get('Dr',0)}\t{res.get('Dw',0)}\t"
                    f"{res.get('D1mr',0)}\t{res.get('D1mw',0)}\t{res.get('DLmr',0)}\t{res.get('DLmw',0)}\t"
                    f"{sp}\t{ds}"
                )
                print(row, flush=True)
                rows.append(row)
    out_tsv.write_text(hdr + "\n" + "\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
