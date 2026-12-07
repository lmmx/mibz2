#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind runner for zero-memset-clamped-direct-open.

Runs both L2_256K (I1=32K,D1=32K,LL=256K) and L3_2M (LL=2M) on w00.bz2 (37 real Wikidata blocks)
and captures total + key per-function event counts into data/callgrind_*.tsv.
"""
import os
import re
import subprocess
import sys
import tempfile

EVENTS_HDR = [
    "Ir", "Dr", "Dw", "I1mr", "D1mr", "D1mw", "ILmr", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"
]

FUNC_PATTERNS = [
    ("memset", r"__memset"),
    ("memcpy", r"__memcpy|__memmove"),
    ("unrle_swar", r"unrle_swar_into_buf"),
    ("unrle_avx2", r"unrle_avx2|unrle_scalar"),
    ("chase", r"chase_batch_"),
    ("spell", r"spell_p32_"),
    ("induced", r"induced_aos"),
    ("eliminate", r"eliminate"),
    ("wire", r"wire_fwd_"),
]


def parse_callgrind(path: str):
    events = []
    totals = {}
    with open(path, "r", encoding="utf-8", errors="replace") as f:
        for line in f:
            if line.startswith("events:"):
                events = line.split()[1:]
            elif line.startswith("summary:"):
                vals = [int(x) for x in line.split()[1:]]
                totals = dict(zip(events, vals))
                break

    func_sums = {
        name: {"Ir": 0, "Dw": 0, "D1mr": 0, "DLmr": 0, "DLmw": 0, "Bcm": 0}
        for name, _ in FUNC_PATTERNS
    }
    ann = subprocess.run(
        [
            "callgrind_annotate",
            "--auto=no",
            "--show-percs=no",
            "--threshold=100",
            "--show=Ir,Dw,D1mr,DLmr,DLmw,Bcm",
            path,
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        check=True,
    )
    cols = ["Ir", "Dw", "D1mr", "DLmr", "DLmw", "Bcm"]
    in_table = False
    for line in ann.stdout.splitlines():
        if "file:function" in line:
            in_table = True
            continue
        if not in_table:
            continue
        s = line.strip()
        if not s or s.startswith("---"):
            continue
        parts = s.split(None, 6)
        if len(parts) < 7:
            continue
        fn_desc = parts[6]
        matched = None
        for key, pat in FUNC_PATTERNS:
            if re.search(pat, fn_desc):
                matched = key
                break
        if not matched:
            continue
        for ev, tok in zip(cols, parts[:6]):
            if tok == ".":
                continue
            val = int(tok.replace(",", ""))
            func_sums[matched][ev] += val
    return totals, func_sums


def run_one(binary: str, arm: str, corpus: str, ll_spec: str, cold16: bool = False):
    with tempfile.NamedTemporaryFile(prefix="cg_", suffix=".out", delete=False) as tf:
        out_path = tf.name
    try:
        cmd = [
            "valgrind",
            "--tool=callgrind",
            "--cache-sim=yes",
            "--branch-sim=yes",
            "--I1=32768,8,64",
            "--D1=32768,8,64",
            f"--LL={ll_spec}",
            f"--callgrind-out-file={out_path}",
            binary,
            "one",
            arm,
            corpus,
        ]
        if cold16:
            cmd.append("--cold16")
        res = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, check=True)
        totals, fsums = parse_callgrind(out_path)
        return totals, fsums, res.stdout.strip()
    finally:
        if os.path.exists(out_path):
            os.remove(out_path)


def main():
    binary = sys.argv[1]
    corpus = sys.argv[2]
    out_dir = sys.argv[3]
    arms = sys.argv[4].split(",")
    os.makedirs(out_dir, exist_ok=True)

    geoms = [
        ("L2_256K", "262144,8,64"),
        ("L3_2M", "2097152,16,64"),
    ]
    tot_path = os.path.join(out_dir, "callgrind_totals.tsv")
    fn_path = os.path.join(out_dir, "callgrind_funcs.tsv")

    with open(tot_path, "w") as ft, open(fn_path, "w") as ff:
        ft.write("geom\tarm\t" + "\t".join(EVENTS_HDR) + "\n")
        ff.write("geom\tarm\tfunc\tIr\tDw\tD1mr\tDLmr\tDLmw\tBcm\n")
        for gname, ll in geoms:
            for arm in arms:
                totals, fsums, line = run_one(binary, arm, corpus, ll)
                row = [gname, arm] + [str(totals.get(e, 0)) for e in EVENTS_HDR]
                ft.write("\t".join(row) + "\n")
                ft.flush()
                for key, _ in FUNC_PATTERNS:
                    d = fsums[key]
                    ff.write(
                        f"{gname}\t{arm}\t{key}\t{d['Ir']}\t{d['Dw']}\t{d['D1mr']}\t{d['DLmr']}\t{d['DLmw']}\t{d['Bcm']}\n"
                    )
                ff.flush()
                print(
                    f"[{gname}] {arm:<24} Ir={totals.get('Ir',0):>11,} Dw={totals.get('Dw',0):>10,} "
                    f"DLmr={totals.get('DLmr',0):>9,} DLmw={totals.get('DLmw',0):>9,} "
                    f"Bcm={totals.get('Bcm',0):>9,} memset_Dw={fsums['memset']['Dw']:>10,}",
                    flush=True,
                )


if __name__ == "__main__":
    main()
