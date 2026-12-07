#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind L1/L2 (256 KiB) and 8W-slice L3 (2 MiB) dissection."""
import argparse
import os
import re
import subprocess

CORPORA = [
    ("keyed_r08", 12582912),
    ("keyed_r13", 12582912),
    ("open_low_rn", 14400420),
    ("open_mid_rn", 14400821),
    ("text", 8388608),
]

ARMS = [
    "C1_v2b_w4",
    "C2_co12_s16_s8",
    "A1_co12_s32_s8",
    "A1b_co12_s64_s8",
    "A2_pw16_b4_slab",
    "A3_direct_out_s16",
    "P2_full_k12_s32_w8",
    "P3_full_k12_s32_w16",
    "P4_full_k12_s64_w16",
]


def parse_cg_summary(path: str) -> dict:
    txt = open(path).read()
    ev = re.search(r"^events:\s*(.+)$", txt, re.M).group(1).split()
    sm = list(map(int, re.search(r"^summary:\s*(.+)$", txt, re.M).group(1).split()))
    return dict(zip(ev, sm))


def parse_cg_phases(path: str) -> dict:
    phases = {
        "scan_p1": 0,
        "induced": 0,
        "wire": 0,
        "chase": 0,
        "spell_walk": 0,
        "rle_crc": 0,
        "other": 0,
    }
    out = subprocess.check_output(
        ["callgrind_annotate", "--inclusive=no", "--threshold=99.9", path],
        text=True,
    )
    for line in out.splitlines():
        m = re.match(r"^\s*([0-9,]+)\s+\([^)]+\)\s+.*?\s{2,}(.+)$", line)
        if not m:
            continue
        ir = int(m.group(1).replace(",", ""))
        sym = m.group(2)
        if any(k in sym for k in ["read_item_fused", "decode_run", "flush_chunk", "V2MaximalSink", "StreamOpenSink", "StreamPass", "push_batch", "outq"]):
            phases["scan_p1"] += ir
        elif any(k in sym for k in ["induced_aos6", "AosElim", "packed_dict_code", "endpoint"]):
            phases["induced"] += ir
        elif any(k in sym for k in ["wire_fwd", "wire_xor"]):
            phases["wire"] += ir
        elif any(k in sym for k in ["chase_batch", "phase_a_chase", "Chase::"]):
            phases["chase"] += ir
        elif any(k in sym for k in ["spell_", "lanes::", "walk_cycle_fused", "emit_"]):
            phases["spell_walk"] += ir
        elif any(k in sym for k in ["unrle", "clmul", "crc", "flush_slab", "flush_direct", "flush_stateful", "find_first_quad", "find_stateless_cut"]):
            phases["rle_crc"] += ir
        else:
            phases["other"] += ir
    return phases


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--bz2-dir", required=True)
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    os.makedirs("/tmp/cg_pw", exist_ok=True)
    rows = []
    for corp, raw_b in CORPORA:
        arms = ["C2_co12_s16_s8", "P2_full_k12_s32_w8"] if corp == "text" else ARMS
        bz2_path = os.path.join(args.bz2_dir, f"{corp}.bz2")
        for arm in arms:
            for sim_name, ll_cfg in [("L2_256K", "262144,4,64"), ("L3_2M", "2097152,16,64")]:
                cg_out = f"/tmp/cg_pw/{corp}_{arm}_{sim_name}.out"
                subprocess.run(
                    [
                        "valgrind",
                        "--tool=callgrind",
                        "--cache-sim=yes",
                        "--I1=32768,8,64",
                        "--D1=32768,8,64",
                        f"--LL={ll_cfg}",
                        f"--callgrind-out-file={cg_out}",
                        args.bin,
                        "callgrind-one",
                        corp,
                        arm,
                        "--bz2-file",
                        bz2_path,
                    ],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    check=True,
                )
                sm = parse_cg_summary(cg_out)
                ph = parse_cg_phases(cg_out) if sim_name == "L2_256K" else None
                rows.append((corp, raw_b, arm, sim_name, sm, ph))
                print(
                    f"{corp:12s} {arm:20s} {sim_name:7s} Ir={sm['Ir']:10d} ({sm['Ir']/raw_b:6.3f}/B) D1mr={sm['D1mr']:8d} DLmr={sm['DLmr']:8d} DLmw={sm['DLmw']:7d}",
                    flush=True,
                )

    # Reuse L2 phase counts on L3 rows for identical (corp, arm)
    phase_map = {(c, a): ph for c, _, a, sim, _, ph in rows if sim == "L2_256K"}
    with open(args.out, "w") as f:
        f.write(
            "corpus\tarm\tcache_sim\tIr\tIr_per_B\tD1mr\tD1mw\tDLmr\tDLmw\tp_scan_p1\tp_induced\tp_wire\tp_chase\tp_spell_walk\tp_rle_crc\tp_other\n"
        )
        for corp, raw_b, arm, sim_name, sm, _ in rows:
            ph = phase_map[(corp, arm)]
            f.write(
                f"{corp}\t{arm}\t{sim_name}\t{sm['Ir']}\t{sm['Ir']/raw_b:.4f}\t"
                f"{sm['D1mr']}\t{sm['D1mw']}\t{sm['DLmr']}\t{sm['DLmw']}\t"
                f"{ph['scan_p1']}\t{ph['induced']}\t{ph['wire']}\t{ph['chase']}\t"
                f"{ph['spell_walk']}\t{ph['rle_crc']}\t{ph['other']}\n"
            )


if __name__ == "__main__":
    main()
