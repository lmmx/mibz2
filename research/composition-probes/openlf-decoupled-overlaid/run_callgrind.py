#!/usr/bin/env python3
"""Run deterministic Valgrind Callgrind (L2=256K and L3=2M) and parse stage breakdowns."""

import os
import re
import subprocess
import sys


def parse_summary(path: str) -> dict:
    with open(path) as f:
        text = f.read()
    m = re.search(r"summary:\s+([0-9 ]+)", text)
    ev = re.search(r"events:\s+(.+)", text)
    if not m or not ev:
        return {}
    names = ev.group(1).split()
    vals = [int(x) for x in m.group(1).split()]
    return dict(zip(names, vals))


def parse_functions(cg_out: str) -> dict:
    res = subprocess.run(
        ["callgrind_annotate", "--auto=no", "--threshold=99", cg_out],
        capture_output=True,
        text=True,
        check=True,
    )
    buckets = {
        "pass1": 0,
        "induced": 0,
        "wire": 0,
        "walk": 0,
        "memset": 0,
        "memcpy": 0,
    }
    for line in res.stdout.splitlines():
        m = re.match(r"^\s*([0-9,]+)\s+\([^)]+\)\s+(.+)$", line)
        if not m:
            continue
        ir = int(m.group(1).replace(",", ""))
        fn = m.group(2)
        if "memset" in fn:
            buckets["memset"] += ir
        elif "memcpy" in fn or "memmove" in fn:
            buckets["memcpy"] += ir
        elif "induced" in fn or "AosElim" in fn or "eliminate" in fn or "assign_bottom" in fn:
            buckets["induced"] += ir
        elif "pass1" in fn or "construct_capped" in fn or "within_cap" in fn or "push_slow" in fn:
            buckets["pass1"] += ir
        elif "wire_" in fn or "ReaderOf" in fn:
            buckets["wire"] += ir
        elif (
            "walk_" in fn
            or "run_decoupled" in fn
            or "run_coupled" in fn
            or "spell_batch" in fn
            or "assemble_back" in fn
            or "lanes::" in fn
            or "Walk" in fn
        ):
            buckets["walk"] += ir
    return buckets


def run_one(bin_path: str, arm: str, corpus: str, mode: str, ll_spec: str, tmp_out: str):
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={ll_spec}",
        f"--callgrind-out-file={tmp_out}",
        bin_path,
        "profile",
        arm,
        corpus,
        mode,
    ]
    subprocess.run(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=True)
    summary = parse_summary(tmp_out)
    stages = parse_functions(tmp_out)
    return summary, stages


def main():
    bin_path = sys.argv[1]
    corp_dir = sys.argv[2]
    out_tsv = sys.argv[3]
    subset = sys.argv[4] if len(sys.argv) > 4 else "all"
    tmp_out = f"/tmp/cg_openlf_{os.getpid()}.out"

    all_jobs = {
        "low": [
            (
                "open_low_rn.bz2",
                "open",
                "L2_256K",
                "262144,4,64",
                [
                    "ctrl_shipped",
                    "ctrl_fwd_sota",
                    "ctrl_fwd_sota_lit",
                    "lf_c4_l16",
                    "lf_d8_s32_b128",
                    "lf_d8_s32_lit",
                    "lf_revfwd_k8_s32",
                ],
            ),
            (
                "open_low_rn.bz2",
                "open",
                "L3_2M",
                "2097152,16,64",
                ["ctrl_shipped", "ctrl_fwd_sota_lit", "lf_d8_s32_lit"],
            ),
            (
                "open_low_rn_runts.bz2",
                "worker",
                "L2_256K",
                "262144,4,64",
                ["ctrl_shipped", "ctrl_fwd_sota_lit", "lf_d8_s32_lit"],
            ),
        ],
        "mid_dense": [
            (
                "open_mid_rn.bz2",
                "open",
                "L2_256K",
                "262144,4,64",
                [
                    "ctrl_shipped",
                    "ctrl_fwd_sota",
                    "ctrl_fwd_sota_lit",
                    "lf_c4_l16",
                    "lf_d8_s32_b128",
                    "lf_d8_s32_lit",
                    "lf_revfwd_k8_s32",
                ],
            ),
            (
                "open_mid_rn.bz2",
                "open",
                "L3_2M",
                "2097152,16,64",
                ["ctrl_shipped", "ctrl_fwd_sota_lit", "lf_d8_s32_lit"],
            ),
            (
                "open_dense_rn.bz2",
                "open",
                "L2_256K",
                "262144,4,64",
                ["ctrl_shipped", "ctrl_fwd_sota_lit", "lf_c4_l16", "lf_d8_s32_lit"],
            ),
        ],
    }

    jobs = all_jobs["low"] + all_jobs["mid_dense"] if subset == "all" else all_jobs[subset]
    header = (
        "corpus\tmode\tcache\tarm\tIr\tD1mr\tD1mw\tDLmr\tDLmw\t"
        "pass1_Ir\tinduced_Ir\twire_Ir\twalk_Ir\tmemset_Ir\tmemcpy_Ir"
    )
    write_hdr = not os.path.exists(out_tsv) or os.path.getsize(out_tsv) == 0
    with open(out_tsv, "a") as out_f:
        if write_hdr:
            out_f.write(header + "\n")
            out_f.flush()
            print(header, flush=True)
        for cname, mode, clabel, ll_spec, arms in jobs:
            cpath = os.path.join(corp_dir, cname)
            stem = os.path.splitext(cname)[0]
            for arm in arms:
                s, st = run_one(bin_path, arm, cpath, mode, ll_spec, tmp_out)
                row = (
                    f"{stem}\t{mode}\t{clabel}\t{arm}\t"
                    f"{s.get('Ir',0)}\t{s.get('D1mr',0)}\t{s.get('D1mw',0)}\t"
                    f"{s.get('DLmr',0)}\t{s.get('DLmw',0)}\t"
                    f"{st['pass1']}\t{st['induced']}\t{st['wire']}\t{st['walk']}\t"
                    f"{st['memset']}\t{st['memcpy']}"
                )
                out_f.write(row + "\n")
                out_f.flush()
                print(row, flush=True)
    if os.path.exists(tmp_out):
        os.remove(tmp_out)


if __name__ == "__main__":
    main()
