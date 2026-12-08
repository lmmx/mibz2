#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind (L2=256K and L3=2M 1/10th Comet Lake slice) runner."""

import os
import re
import subprocess
import sys
from pathlib import Path

ARMS = [
    "C2_co16",
    "C2_v2_inllong",
    "C2_v2_dual2inl",
    "C3_orig_dmtf",
    "V1_orig_backra",
    "V4_orig_openlf",
    "M1_clean_dmtf_fwd",
    "M2_lf_w4cold_inllong",
    "M2_lf_w4inl_inllong",
    "M2_lf_w8inl_inllong",
    "M2_lf_w8inl_dual2inl",
    "M2_lf_w16bl_dual2inl",
]


def run_cg(binary: Path, corpus: Path, arm: str, ll_spec: str, out_file: Path):
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--D1=32768,8,64",
        f"--LL={ll_spec}",
        f"--callgrind-out-file={out_file}",
        str(binary),
        "run-one",
        arm,
        str(corpus),
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    txt = out_file.read_text()
    ev = re.search(r"^events:\s*(.+)$", txt, re.M).group(1).split()
    sm = list(map(int, re.search(r"^summary:\s*(.+)$", txt, re.M).group(1).split()))
    return dict(zip(ev, sm))


def main():
    binary = Path(sys.argv[1])
    corpus = Path(sys.argv[2])
    out_tsv = Path(sys.argv[3])
    tmp_dir = Path("/tmp/mibz2-peer4-cg-v2")
    tmp_dir.mkdir(parents=True, exist_ok=True)

    rows = []
    hdr = ["arm", "Ir", "D1mr", "L2_DLmr", "L2_DLmw", "L3_DLmr", "L3_DLmw", "Bc", "Bcm"]
    for arm in ARMS:
        d_l3 = run_cg(binary, corpus, arm, "2097152,16,64", tmp_dir / f"{arm}_l3.out")
        d_l2 = run_cg(binary, corpus, arm, "262144,8,64", tmp_dir / f"{arm}_l2.out")
        row = {
            "arm": arm,
            "Ir": d_l3["Ir"],
            "D1mr": d_l3["D1mr"],
            "L2_DLmr": d_l2["DLmr"],
            "L2_DLmw": d_l2["DLmw"],
            "L3_DLmr": d_l3["DLmr"],
            "L3_DLmw": d_l3["DLmw"],
            "Bc": d_l3["Bc"],
            "Bcm": d_l3["Bcm"],
        }
        rows.append(row)
        print(
            f"{arm:<22} Ir={row['Ir']/1e6:7.2f}M  D1mr={row['D1mr']/1e3:7.1f}k  "
            f"L2mr={row['L2_DLmr']/1e3:6.1f}k  L2mw={row['L2_DLmw']/1e3:6.1f}k  "
            f"L3mr={row['L3_DLmr']/1e3:5.1f}k  L3mw={row['L3_DLmw']/1e3:6.1f}k  "
            f"Bcm={row['Bcm']/1e3:6.1f}k",
            flush=True,
        )

    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    with out_tsv.open("w") as f:
        f.write("\t".join(hdr) + "\n")
        for r in rows:
            f.write("\t".join(str(r[k]) for k in hdr) + "\n")


if __name__ == "__main__":
    main()
