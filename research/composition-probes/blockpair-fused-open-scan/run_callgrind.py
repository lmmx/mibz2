#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind runner for blockpair-fused-open-scan.

Simulates i9-10900K L1d (32 KiB 8-way), L2 (256 KiB 4-way), and 8W-slice L3 (2 MiB 16-way),
attributing self Ir into fine-grained phases:
  huff_pair, huff_solo, mtf, pass1_slot4, induced, wire, walk, rle_crc, finder, other.
"""
import argparse
import os
import re
import subprocess
import sys

PRIMARY_CORPORA = [
    ("open_low_rn", 10801432),
    ("open_mid_rn", 10801676),
    ("keyed_r08", 12582912),
    ("keyed_r13", 12582912),
]

GUARD_CORPORA = [
    ("text", 8388608),
    ("records", 6291456),
    ("random", 6291456),
]

ARMS = [
    "C0_v2b",
    "A1_stream_fix",
    "A2_bp_u32_stream",
    "A3_bp_hybrid_u16",
    "A4_bp_u8_staged",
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
        "huff_pair": 0,
        "huff_solo": 0,
        "mtf": 0,
        "pass1": 0,
        "induced": 0,
        "wire": 0,
        "walk": 0,
        "rle_crc": 0,
        "finder": 0,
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
                    if "finder" in fl_l or "find_all" in fn_l or "find_magics" in fn_l:
                        phases["finder"] += ir
                    elif (
                        "drive_pair" in fn_l
                        or "run_pair_" in fn_l
                        or "try_inline_sub_u32" in fn_l
                        or "huff_pair" in fl_l
                    ):
                        if "symbuf" in fn_l or "replay_into" in fn_l:
                            phases["other"] += ir
                        elif "decode_solo" in fn_l or "parse_header" in fn_l:
                            phases["huff_solo"] += ir
                        else:
                            phases["huff_pair"] += ir
                    elif "fused_huff" in fl_l or "decode_runs" in fn_l or "read_item_fused" in fn_l:
                        phases["huff_solo"] += ir
                    elif "fused_mtf" in fl_l or "prescan_u8" in fn_l or "flush_chunk" in fn_l:
                        phases["mtf"] += ir
                    elif (
                        "push_batch" in fn_l
                        or "push_thin" in fn_l
                        or "push_slow" in fn_l
                        or "stream_open" in fl_l
                        or "stream_fix" in fl_l
                        or ("outq" in fl_l and "reader" not in fn_l)
                    ):
                        phases["pass1"] += ir
                    elif (
                        "induced" in fn_l
                        or "elim" in fn_l
                        or "dictionary" in fn_l
                        or "endpoint" in fl_l
                    ):
                        phases["induced"] += ir
                    elif (
                        "wire_fwd" in fn_l
                        or "wire_xor" in fn_l
                        or ("outq" in fl_l and "reader" in fn_l)
                    ):
                        phases["wire"] += ir
                    elif "lanes" in fl_l or "::walk" in fn_l or "walk_back" in fn_l or "bwt" in fl_l:
                        phases["walk"] += ir
                    elif "rle" in fl_l or "crc" in fl_l or "unrle" in fn_l or "clmul" in fn_l:
                        phases["rle_crc"] += ir
                    else:
                        phases["other"] += ir
    return phases


def run_one(args, corpus, raw_len, arm, cache_lbl, cflags):
    cg_file = os.path.join(args.tmp_dir, f"cg_{corpus}_{arm}_{cache_lbl}.out")
    need_run = True
    if args.reuse and os.path.exists(cg_file):
        try:
            _ = parse_cg_summary(cg_file)
            need_run = False
        except Exception:
            need_run = True
    if need_run:
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            *cflags,
            f"--callgrind-out-file={cg_file}",
            args.bin,
            "cg",
            "--extra-dir",
            args.extra_dir,
            "--corpus",
            corpus,
            "--arm",
            arm,
            "--l1-gate",
            str(args.l1_gate),
        ]
        proc = subprocess.run(cmd, capture_output=True, text=True)
        if proc.returncode != 0:
            raise RuntimeError(f"valgrind failed for {corpus}/{arm}/{cache_lbl}:\n{proc.stderr}")
    sm = parse_cg_summary(cg_file)
    ph = parse_cg_phases(cg_file)
    ir = sm["Ir"]
    row = {
        "corpus": corpus,
        "arm": arm,
        "cache": cache_lbl,
        "Ir": ir,
        "Ir_per_B": ir / raw_len,
        "D1mr": sm.get("D1mr", 0),
        "DLmr": sm.get("DLmr", 0),
        "DLmw": sm.get("DLmw", 0),
        **ph,
    }
    print(
        f"{corpus:12} {arm:18} {cache_lbl:7} Ir={ir:11d} ({ir/raw_len:6.3f}/B) "
        f"D1mr={row['D1mr']:8d} DLmr={row['DLmr']:8d} "
        f"hPair={ph['huff_pair']/1e6:5.2f}M hSolo={ph['huff_solo']/1e6:5.2f}M "
        f"mtf={ph['mtf']/1e6:5.2f}M p1={ph['pass1']/1e6:5.2f}M",
        flush=True,
    )
    return row


def main():
    from concurrent.futures import ThreadPoolExecutor

    ap = argparse.ArgumentParser()
    ap.add_argument("--bin", required=True)
    ap.add_argument("--extra-dir", required=True)
    ap.add_argument("--out-tsv", required=True)
    ap.add_argument("--l1-gate", type=int, default=8)
    ap.add_argument("--tmp-dir", default="/tmp/bp_cg")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--corpora", default="")
    ap.add_argument("--caches", default="L2_256K,L3_2M")
    ap.add_argument("--reuse", action="store_true")
    args = ap.parse_args()

    os.makedirs(args.tmp_dir, exist_ok=True)
    os.makedirs(os.path.dirname(os.path.abspath(args.out_tsv)), exist_ok=True)

    all_corpora = PRIMARY_CORPORA + GUARD_CORPORA
    if args.corpora:
        wanted = set(args.corpora.split(","))
        all_corpora = [c for c in all_corpora if c[0] in wanted]
    all_caches = [
        ("L2_256K", ["--I1=32768,8,64", "--D1=32768,8,64", "--LL=262144,4,64"]),
        ("L3_2M", ["--I1=32768,8,64", "--D1=32768,8,64", "--LL=2097152,16,64"]),
    ]
    wanted_caches = set(args.caches.split(","))
    caches = [c for c in all_caches if c[0] in wanted_caches]
    tasks = [
        (corpus, raw_len, arm, cache_lbl, cflags)
        for corpus, raw_len in all_corpora
        for arm in ARMS
        for cache_lbl, cflags in caches
    ]
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        rows = list(pool.map(lambda t: run_one(args, *t), tasks))

    cols = [
        "corpus",
        "arm",
        "cache",
        "Ir",
        "Ir_per_B",
        "D1mr",
        "DLmr",
        "DLmw",
        "huff_pair",
        "huff_solo",
        "mtf",
        "pass1",
        "induced",
        "wire",
        "walk",
        "rle_crc",
        "finder",
        "other",
    ]
    with open(args.out_tsv, "w") as f:
        f.write("\t".join(cols) + "\n")
        for r in rows:
            vals = [f"{r[c]:.4f}" if c == "Ir_per_B" else str(r[c]) for c in cols]
            f.write("\t".join(vals) + "\n")
    print(f"Wrote {len(rows)} rows to {args.out_tsv}")


if __name__ == "__main__":
    main()
