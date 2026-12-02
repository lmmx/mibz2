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
    ("text", 6291456),
]

ARMS = [
    "P1_v2b_w4",
    "C1_co16_k8",
    "T1_zcp_s64_k8",
    "T2_rd_s64_k8",
    "V2_cod32_k8",
    "V2_cod32_k12",
    "V2_cod64_k8",
    "V2_rdd64_k8",
    "T3_dmtf_co16_k8",
    "V2_full_cod32_k12",
    "V2_full_cod64_k12",
    "V2_full_rdd64_k8",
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
        "huff_mtf_p1": 0,
        "induced": 0,
        "wire": 0,
        "walk_chase": 0,
        "walk_spell": 0,
        "rle_crc": 0,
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
                    or ("outq" in fl_l and "reader" in fn_l)
                ):
                    phases["wire"] += ir
                elif "chase_batch" in fn_l or "chase>::run" in fn_l or "chase>::start" in fn_l:
                    phases["walk_chase"] += ir
                elif (
                    "spell_codes_into_slab" in fn_l
                    or "spell_cycle_fused" in fn_l
                    or "spell_slice_through_slab" in fn_l
                    or "walk_cycle_rle_crc" in fn_l
                    or "walk_rolling_impl" in fn_l
                    or "lanes" in fl_l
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
                    "huff" in fn_l
                    or "huff" in fl_l
                    or "mtf" in fn_l
                    or "mtf" in fl_l
                    or "prescan" in fn_l
                    or "push_batch" in fn_l
                    or "emit_direct" in fn_l
                    or "outq" in fl_l
                    or "stream_open" in fl_l
                    or "direct_mtf" in fl_l
                ):
                    phases["huff_mtf_p1"] += ir
                else:
                    phases["other"] += ir
    return phases


def run_one(binary: str, bz2_path: str, arm: str, ll_spec: str, out_file: str) -> dict:
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={ll_spec}",
        "--collect-atstart=no",
        "--toggle-collect=*callgrind_decode_region*",
        f"--callgrind-out-file={out_file}",
        binary,
        "callgrind-file",
        bz2_path,
        arm,
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    if "CALLGRIND_OK" not in res.stdout:
        raise RuntimeError(f"callgrind failed for {bz2_path} {arm}: {res.stderr}")
    return parse_cg_summary(out_file)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--corpus-dir", required=True)
    ap.add_argument("--out-tsv", required=True)
    ap.add_argument("--tmp-dir", default="/tmp/dmrs_cg")
    args = ap.parse_args()

    os.makedirs(args.tmp_dir, exist_ok=True)
    os.makedirs(os.path.dirname(os.path.abspath(args.out_tsv)), exist_ok=True)

    rows = []
    for cname, raw_len in CORPORA:
        bz2_path = os.path.join(args.corpus_dir, f"{cname}.bz2")
        if not os.path.exists(bz2_path):
            print(f"SKIP missing {bz2_path}")
            continue
        arms_for = ARMS if cname != "text" else ["P1_v2b_w4", "C1_co16_k8", "T3_dmtf_co16_k8", "V2_full_cod64_k12"]
        for arm in arms_for:
            f_l2 = os.path.join(args.tmp_dir, f"{cname}_{arm}_l2.out")
            f_l3 = os.path.join(args.tmp_dir, f"{cname}_{arm}_l3.out")
            s_l2 = run_one(args.bin, bz2_path, arm, "262144,4,64", f_l2)
            s_l3 = run_one(args.bin, bz2_path, arm, "2097152,16,64", f_l3)
            ph = parse_cg_phases(f_l3)
            ir = s_l3["Ir"]
            row = {
                "corpus": cname,
                "arm": arm,
                "raw_bytes": raw_len,
                "Ir": ir,
                "Ir_per_B": ir / raw_len,
                "D1mr": s_l3["D1mr"],
                "D1mw": s_l3["D1mw"],
                "L2_DLmr": s_l2["DLmr"],
                "L2_DLmw": s_l2["DLmw"],
                "L3_DLmr": s_l3["DLmr"],
                "L3_DLmw": s_l3["DLmw"],
                **ph,
            }
            rows.append(row)
            print(
                f"{cname:12s} {arm:20s} Ir={ir/1e6:6.2f}M ({ir/raw_len:5.2f}/B) "
                f"D1mr={s_l3['D1mr']/1e3:7.1f}k L2mr={s_l2['DLmr']/1e3:7.1f}k "
                f"L3mr={s_l3['DLmr']/1e3:6.2f}k L3mw={s_l3['DLmw']/1e3:6.1f}k "
                f"p1={ph['huff_mtf_p1']/1e6:5.2f}M chase={ph['walk_chase']/1e6:5.2f}M spell={ph['walk_spell']/1e6:5.2f}M",
                flush=True,
            )

    cols = [
        "corpus",
        "arm",
        "raw_bytes",
        "Ir",
        "Ir_per_B",
        "D1mr",
        "D1mw",
        "L2_DLmr",
        "L2_DLmw",
        "L3_DLmr",
        "L3_DLmw",
        "huff_mtf_p1",
        "induced",
        "wire",
        "walk_chase",
        "walk_spell",
        "rle_crc",
        "other",
    ]
    with open(args.out_tsv, "w") as out:
        out.write("\t".join(cols) + "\n")
        for r in rows:
            out.write(
                "\t".join(
                    f"{r[c]:.4f}" if isinstance(r[c], float) else str(r[c]) for c in cols
                )
                + "\n"
            )
    print(f"Wrote {args.out_tsv} ({len(rows)} rows)")


if __name__ == "__main__":
    main()
