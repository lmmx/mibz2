#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind L1/L2 (256 KiB) and 8W-slice L3 (2 MiB) phase dissection."""
import argparse
import os
import re
import subprocess

CORPORA = [
    ("keyed_r08", 12582912),
    ("keyed_r13", 12582912),
    ("open_low_rn", 14400420),
    ("open_mid_rn", 14400821),
]


def parse_cg_summary(path: str) -> dict:
    txt = open(path).read()
    ev = re.search(r"^events:\s*(.+)$", txt, re.M).group(1).split()
    sm = list(map(int, re.search(r"^summary:\s*(.+)$", txt, re.M).group(1).split()))
    return dict(zip(ev, sm))


def _resolve_id(val: str, table: dict) -> str:
    if val.startswith("("):
        end = val.find(")")
        if end > 1:
            cid = val[1:end]
            rest = val[end + 1 :].strip()
            if rest:
                table[cid] = rest
                return rest
            return table.get(cid, "")
    return val


def parse_cg_phases(path: str) -> dict:
    phases = {
        "scan_mtf_p1": 0,
        "induced": 0,
        "wire": 0,
        "walk_chase": 0,
        "walk_spell": 0,
        "rle_crc": 0,
        "memset": 0,
        "other": 0,
    }
    fn_map = {}
    fl_map = {}
    cur_fn = ""
    cur_fl = ""
    in_calls = False
    with open(path) as f:
        for line in f:
            if line.startswith("fn="):
                cur_fn = _resolve_id(line[3:].strip(), fn_map)
                in_calls = False
            elif line.startswith(("fl=", "fe=", "fi=")):
                cur_fl = _resolve_id(line[3:].strip(), fl_map)
                in_calls = False
            elif line.startswith("cfn="):
                _resolve_id(line[4:].strip(), fn_map)
            elif line.startswith(("cfl=", "cfi=")):
                _resolve_id(line[4:].strip(), fl_map)
            elif line.startswith("calls="):
                in_calls = True
            elif line and (line[0].isdigit() or line[0] in "+-*"):
                if in_calls:
                    in_calls = False
                    continue
                parts = line.split()
                if len(parts) < 2:
                    continue
                try:
                    ir = int(parts[1])
                except ValueError:
                    continue
                fn_l = cur_fn.lower()
                fl_l = cur_fl.lower()
                if "memset" in fn_l:
                    phases["memset"] += ir
                elif (
                    "induced" in fn_l
                    or "elim" in fn_l
                    or "dictionary" in fn_l
                    or "assign_bottom" in fn_l
                    or "spelling_hash" in fn_l
                    or "endpoint" in fl_l
                ):
                    phases["induced"] += ir
                elif (
                    "wire_lf" in fn_l
                    or "wire_cross" in fn_l
                    or "wire_xor" in fn_l
                    or ("outq" in fl_l and "reader" in fn_l)
                ):
                    phases["wire"] += ir
                elif "chase_batch" in fn_l or "chase<" in fn_l or "chase>::" in fn_l:
                    phases["walk_chase"] += ir
                elif (
                    "spell_cycle_fused" in fn_l
                    or "spell_slice_through_slab" in fn_l
                    or "walk_cycle" in fn_l
                    or "walk_decoupled" in fn_l
                    or "spell_batch" in fn_l
                    or "lanes" in fl_l
                    or "backra" in fl_l
                    or "::walk" in fn_l
                ):
                    phases["walk_spell"] += ir
                elif (
                    "flush_slab_simd" in fn_l
                    or "flush_stateful" in fn_l
                    or "rle" in fl_l
                    or "crc" in fl_l
                    or "unrle" in fn_l
                    or "clmul" in fn_l
                ):
                    phases["rle_crc"] += ir
                elif (
                    "flush_chunk" in fn_l
                    or "direct_mtf" in fl_l
                    or "fused_huff" in fl_l
                    or "fused_mtf" in fl_l
                    or "outq" in fl_l
                    or "push_run_direct" in fn_l
                    or "push_batch" in fn_l
                    or "pass1" in fn_l
                ):
                    phases["scan_mtf_p1"] += ir
                else:
                    phases["other"] += ir
    return phases


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("bin_path")
    ap.add_argument("bz2_dir")
    ap.add_argument("out_tsv")
    ap.add_argument(
        "--arms",
        default="C1_fwd_v2b,C2_fwd_col1rc,C3_fwd_dmtf_col1rc,V1_lf_dmtf_backra,V2_lf_dmtf_co_k8_s16,V4_lf_dmtf_co_k12_s32,V5_lf_dmtf_co_k12_s64",
    )
    args = ap.parse_args()

    tmp_dir = "/tmp/dmtf_openlf_cg_3"
    os.makedirs(tmp_dir, exist_ok=True)
    arms = [a.strip() for a in args.arms.split(",") if a.strip()]

    header = (
        "corpus\tarm\tcache_sim\tIr\tIr_per_B\tD1mr\tDLmr\tDLmw"
        "\tp_scan_mtf_p1\tp_induced\tp_wire\tp_chase\tp_spell_walk\tp_rle_crc\tp_memset\tp_other"
    )
    rows = [header]
    print(header, flush=True)
    for cname, raw_len in CORPORA:
        bz2_path = os.path.join(args.bz2_dir, f"{cname}.bz2")
        for arm in arms:
            for sim_name, ll in [("L2_256K", "262144,4,64"), ("L3_2M", "2097152,16,64")]:
                outf = os.path.join(tmp_dir, f"{cname}_{arm}_{sim_name}.out")
                cmd = [
                    "valgrind",
                    "--tool=callgrind",
                    "--cache-sim=yes",
                    "--D1=32768,8,64",
                    f"--LL={ll}",
                    f"--callgrind-out-file={outf}",
                    args.bin_path,
                    "--callgrind-file",
                    bz2_path,
                    "--arm",
                    arm,
                ]
                res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                if res.returncode != 0:
                    raise RuntimeError(f"callgrind failed {cname}/{arm}/{sim_name}: {res.stderr}")
                s = parse_cg_summary(outf)
                ph = parse_cg_phases(outf)
                ir = s["Ir"]
                row = (
                    f"{cname}\t{arm}\t{sim_name}\t{ir}\t{ir / raw_len:.3f}\t"
                    f"{s.get('D1mr', 0)}\t{s.get('DLmr', 0)}\t{s.get('DLmw', 0)}\t"
                    f"{ph['scan_mtf_p1']}\t{ph['induced']}\t{ph['wire']}\t"
                    f"{ph['walk_chase']}\t{ph['walk_spell']}\t{ph['rle_crc']}\t"
                    f"{ph['memset']}\t{ph['other']}"
                )
                rows.append(row)
                print(row, flush=True)
    with open(args.out_tsv, "w") as f:
        f.write("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()
