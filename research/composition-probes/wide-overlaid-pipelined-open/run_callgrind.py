#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind L1/L2 (256 KiB) and 8W-slice L3 (2 MiB) sweep."""
import os
import re
import subprocess
import sys

CORPORA = [
    ("open_low_rn", 10801432),
    ("open_mid_rn", 10801676),
    ("keyed_r08", 12582912),
    ("keyed_r13", 12582912),
]

ARMS = [
    "C0_ship",
    "C0_unfused",
    "C1_L16_E0_W4",
    "A_L16_E2_W4",
    "A_L16_E2a_W4",
    "V2b_L16_S8_E0_W4",
    "V2b_L16_S8_E2a_W4",
    "A_L24_E2a_W4",
    "A_L32_E2a_W4",
    "A_L16_E2_WP4",
    "A_L24_E2_W6",
    "A_L24_E2_W8",
    "A_L16_E2a_W8B",
]

L3_ARMS = {
    "C0_unfused",
    "C1_L16_E0_W4",
    "A_L16_E2a_W4",
    "V2b_L16_S8_E0_W4",
    "V2b_L16_S8_E2a_W4",
    "A_L24_E2a_W4",
    "A_L32_E2a_W4",
    "A_L16_E2a_W8B",
}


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
    """Group self Ir by phase from callgrind output (resolving compressed IDs)."""
    phases = {"scan_mtf_pass1": 0, "induced": 0, "wire": 0, "walk": 0, "rle_crc": 0, "other": 0}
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
            elif line.startswith("fl=") or line.startswith("fe=") or line.startswith("fi="):
                cur_fl = _resolve_id(line[3:].strip(), fl_map)
                in_calls = False
            elif line.startswith("cfn="):
                _resolve_id(line[4:].strip(), fn_map)
            elif line.startswith("cfl=") or line.startswith("cfi="):
                _resolve_id(line[4:].strip(), fl_map)
            elif line.startswith("calls="):
                in_calls = True
            elif line and (line[0].isdigit() or line[0] in "+-*"):
                if in_calls:
                    in_calls = False
                    continue
                parts = line.split()
                if len(parts) >= 2:
                    try:
                        ir = int(parts[1])
                    except ValueError:
                        continue
                    fn_l = cur_fn.lower()
                    fl_l = cur_fl.lower()
                    if (
                        "induced" in fn_l
                        or "elim" in fn_l
                        or "dictionary" in fn_l
                        or "assign_bottom" in fn_l
                        or "spelling_hash" in fn_l
                        or "endpoint" in fl_l
                    ):
                        phases["induced"] += ir
                    elif (
                        "wire_fwd" in fn_l
                        or "wire_xor" in fn_l
                        or "wire_open" in fn_l
                        or ("outq" in fl_l and "reader" in fn_l)
                    ):
                        phases["wire"] += ir
                    elif (
                        "lanes" in fl_l
                        or "::walk" in fn_l
                        or "run_pipelined" in fn_l
                        or "run_batched8" in fn_l
                        or "emit_direct" in fn_l
                        or "emit_runs" in fn_l
                        or "open_walk" in fn_l
                    ):
                        phases["walk"] += ir
                    elif "rle" in fl_l or "crc" in fl_l or "unrle" in fn_l or "clmul" in fn_l:
                        phases["rle_crc"] += ir
                    elif (
                        "flush_chunk" in fn_l
                        or "decode_runs" in fn_l
                        or "push_batch" in fn_l
                        or "push_slot8" in fn_l
                        or "push_slow" in fn_l
                        or "take_chunk" in fn_l
                        or "stream_open" in fn_l
                        or "stream_pass" in fn_l
                        or "fused_huff" in fl_l
                        or "fused_mtf" in fl_l
                        or "stream_open" in fl_l
                        or "fast_seg" in fl_l
                        or "outq" in fl_l
                        or "huff" in fl_l
                        or "runs" in fl_l
                        or "block" in fl_l
                        or "mtf" in fl_l
                    ):
                        phases["scan_mtf_pass1"] += ir
                    else:
                        phases["other"] += ir
    return phases


def main():
    import argparse

    ap = argparse.ArgumentParser()
    ap.add_argument("bin_path")
    ap.add_argument("extra_dir")
    ap.add_argument("out_tsv")
    ap.add_argument("--resume", action="store_true", help="Reuse existing non-empty .out files")
    ap.add_argument("--corpora", default="", help="Comma-separated subset of corpora to run")
    ap.add_argument("--arms", default="", help="Comma-separated subset of arms to run")
    ap.add_argument("--collect-all", action="store_true", help="Write TSV from all existing .out files without running valgrind")
    args = ap.parse_args()

    os.makedirs("target/cg", exist_ok=True)
    wanted_corpora = set(c for c in args.corpora.split(",") if c)
    wanted_arms = set(a for a in args.arms.split(",") if a)

    header = "corpus\tarm\tcache_sim\tIr\tIr_per_B\tD1mr\tDLmr\tDLmw\tp_scan_p1\tp_induced\tp_wire\tp_walk\tp_rle_crc\tp_other"
    rows = [header]
    print(header, flush=True)
    for cname, raw_len in CORPORA:
        if wanted_corpora and cname not in wanted_corpora:
            continue
        for arm in ARMS:
            if wanted_arms and arm not in wanted_arms:
                continue
            for sim_name, ll in [("L2_256K", "262144,4,64"), ("L3_2M", "2097152,16,64")]:
                if sim_name == "L3_2M" and arm not in L3_ARMS:
                    continue
                outf = f"target/cg/{cname}_{arm}_{sim_name}.out"
                if args.collect_all:
                    if not (os.path.exists(outf) and os.path.getsize(outf) > 0):
                        continue
                elif not (args.resume and os.path.exists(outf) and os.path.getsize(outf) > 0):
                    cmd = [
                        "valgrind",
                        "--tool=callgrind",
                        "--cache-sim=yes",
                        "--D1=32768,8,64",
                        f"--LL={ll}",
                        f"--callgrind-out-file={outf}",
                        args.bin_path,
                        "callgrind-one",
                        "--extra-dir",
                        args.extra_dir,
                        "--corpus",
                        cname,
                        "--arm",
                        arm,
                    ]
                    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                d = parse_cg_summary(outf)
                ph = parse_cg_phases(outf)
                ir = d["Ir"]
                line = (
                    f"{cname}\t{arm}\t{sim_name}\t{ir}\t{ir/raw_len:.3f}\t"
                    f"{d['D1mr']}\t{d['DLmr']}\t{d['DLmw']}\t"
                    f"{ph['scan_mtf_pass1']}\t{ph['induced']}\t{ph['wire']}\t"
                    f"{ph['walk']}\t{ph['rle_crc']}\t{ph['other']}"
                )
                rows.append(line)
                print(line, flush=True)
    with open(args.out_tsv, "w") as f:
        f.write("\n".join(rows) + "\n")


if __name__ == "__main__":
    main()

