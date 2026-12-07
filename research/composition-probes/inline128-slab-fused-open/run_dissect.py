#!/usr/bin/env python3
"""Deterministic Valgrind Callgrind (L1=32K, LL=2M) per-stage dissection & objdump audit."""
import re
import subprocess
import sys
from pathlib import Path

BIN = Path("./target/release/inline128-slab-fused-open")
CORPORA_DIR = Path(".corpora")
DATA_DIR = Path("data")
DATA_DIR.mkdir(exist_ok=True)

ALL_ARMS = [
    "C0_ship",
    "C1_matched",
    "V1_aos6",
    "V2a_i128p8",
    "V2b_i128u9",
    "V3a_gather",
    "V3b_spec_vec",
    "V4_comp_contig",
    "V5_comp_vec",
    "V5_comp_stitch",
]

KEY_ARMS = [
    "C1_matched",
    "V1_aos6",
    "V2a_i128p8",
    "V2b_i128u9",
    "V3a_gather",
    "V3b_spec_vec",
    "V4_comp_contig",
    "V5_comp_vec",
]


def parse_callgrind(cg_file: Path) -> tuple[dict[str, int], dict[str, dict[str, int]]]:
    """Parse exact totals from raw callgrind file + per-function inclusive metrics."""
    events = []
    totals = {}
    with cg_file.open() as f:
        for ln in f:
            if ln.startswith("events:"):
                events = ln.split(":", 1)[1].split()
            elif ln.startswith("summary:"):
                vals = [int(x) for x in ln.split(":", 1)[1].split()]
                totals = {events[i]: vals[i] for i in range(min(len(events), len(vals)))}
                break

    out = subprocess.check_output(
        ["callgrind_annotate", "--inclusive=yes", str(cg_file)],
        text=True,
        stderr=subprocess.DEVNULL,
    )
    cols = []
    rows = {}
    for line in out.splitlines():
        if not cols and "Ir" in line and "DLmr" in line and "file:function" in line:
            cols = [c for c in line.split() if c != "file:function"]
            continue
        if not cols:
            continue
        s = line.rstrip()
        if not s.endswith("]"):
            continue
        # Remove trailing " [binary]"
        lb = s.rfind(" [")
        if lb < 0:
            continue
        body = s[:lb]
        # Match exactly len(cols) pairs of `NUM (PCT%)` at the start
        m = re.match(r"^\s*((?:[0-9,]+\s+\([^)]+\)\s+)+)\s*(\S.*)$", body)
        if not m:
            continue
        nums_str = re.sub(r"\([^)]*\)", "", m.group(1)).replace(",", "").split()
        if len(nums_str) < len(cols):
            continue
        fn_name = m.group(2).strip()
        rec = {cols[i]: int(nums_str[i]) for i in range(len(cols))}
        if fn_name not in rows or rec["Ir"] > rows[fn_name]["Ir"]:
            rows[fn_name] = rec
    return totals, rows


def sum_stage(rows: dict, needles: list[str]) -> dict[str, int]:
    keys = ["Ir", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm"]
    acc = {k: 0 for k in keys}
    for fn, rec in rows.items():
        if any(nd in fn for nd in needles):
            for k in keys:
                acc[k] += rec.get(k, 0)
    return acc


def _run_one_cg(corp: str, arm: str, dump_top: bool = False) -> tuple[str, str, str]:
    bz2_path = CORPORA_DIR / f"{corp}.bz2"
    cg_out = DATA_DIR / f"cg_{corp}_{arm}.out"
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        "--LL=2097152,16,64",
        "--collect-atstart=no",
        "--toggle-collect=*run_arm_over_blocks*",
        f"--callgrind-out-file={cg_out}",
        str(BIN),
        "--callgrind",
        str(bz2_path),
        "--arm",
        arm,
    ]
    subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    tot, rows = parse_callgrind(cg_out)
    if dump_top:
        top_lines = ["Ir\tD1mr\tDLmr\tDLmw\tBc\tBcm\tfunction\n"]
        for fn, rec in sorted(rows.items(), key=lambda kv: kv[1].get("Ir", 0), reverse=True)[:35]:
            top_lines.append(
                f"{rec.get('Ir',0)}\t{rec.get('D1mr',0)}\t{rec.get('DLmr',0)}\t"
                f"{rec.get('DLmw',0)}\t{rec.get('Bc',0)}\t{rec.get('Bcm',0)}\t{fn}\n"
            )
        (DATA_DIR / f"callgrind_top_{corp}_{arm}.tsv").write_text("".join(top_lines))
    p1 = sum_stage(rows, ["::pass1_shipped", "::pass1_slot4"])
    ind = sum_stage(
        rows,
        [
            "::induced_with",
            "::induced_aos6",
            "::induced_i128_pack8",
            "::induced_i128_unpack9",
        ],
    )
    wire = sum_stage(rows, ["::wire_fwd_edges"])
    walk_rle = sum_stage(
        rows,
        [
            "::walk_shipped_rle_crc",
            "::walk_gather_rle_crc",
            "::walk_spec_slab_rle_crc",
        ],
    )
    line = (
        f"{corp}\t{arm}\t{tot.get('Ir',0)}\t{tot.get('D1mr',0)}\t{tot.get('DLmr',0)}\t"
        f"{tot.get('DLmw',0)}\t{tot.get('Bc',0)}\t{tot.get('Bcm',0)}\t"
        f"{p1['Ir']}\t{ind['Ir']}\t{wire['Ir']}\t{walk_rle['Ir']}\n"
    )
    cg_out.unlink(missing_ok=True)
    print(
        f"CG {corp:14s} {arm:15s} Ir={tot.get('Ir',0):11d} D1mr={tot.get('D1mr',0):8d} "
        f"DLmr={tot.get('DLmr',0):8d} DLmw={tot.get('DLmw',0):8d} "
        f"p1={p1['Ir']:10d} ind={ind['Ir']:10d} walk+rle={walk_rle['Ir']:10d}",
        flush=True,
    )
    return corp, arm, line


def run_callgrind_matrix(corpora_arms: list[tuple[str, list[str]]], out_name: str):
    from concurrent.futures import ThreadPoolExecutor

    tasks = [
        (corp, arm, corp == "open_low_rn" and arm in ("C1_matched", "V3a_gather", "V3b_spec_vec"))
        for corp, arms in corpora_arms
        for arm in arms
    ]
    out_path = DATA_DIR / out_name
    header = "corpus\tarm\ttotal_Ir\tD1mr\tDLmr\tDLmw\tBc\tBcm\tpass1_Ir\tinduced_Ir\twire_Ir\twalk_rle_Ir\n"
    out_path.write_text(header)
    with ThreadPoolExecutor(max_workers=2) as pool:
        for _, _, ln in pool.map(lambda ca: _run_one_cg(ca[0], ca[1], ca[2]), tasks):
            with out_path.open("a") as f:
                f.write(ln)


def run_objdump_audit():
    out = subprocess.check_output(["objdump", "-d", "--demangle", str(BIN)], text=True)
    funcs = {}
    cur = None
    for line in out.splitlines():
        if line.endswith(">:"):
            cur = line
            funcs[cur] = []
        elif cur is not None and re.match(r"^\s+[0-9a-f]+:\s", line):
            funcs[cur].append(line)

    targets = [
        ("narrow_elim_plain", lambda k: "narrow_wide::Elim<" in k and "Narrow>>::eliminate::<false>" in k),
        ("aos6_elim_plain", lambda k: "aos6::Elim>::eliminate::<false>" in k),
        ("i128p8_elim_plain", lambda k: "ElimP8>::eliminate::<false>" in k),
        ("i128u9_elim_plain", lambda k: "ElimU9>::eliminate::<false>" in k),
        ("induced_narrow", lambda k: "narrow_wide::induced_with::<" in k and "Narrow>" in k),
        ("induced_aos6", lambda k: "aos6::induced_aos6" in k),
        ("induced_i128p8", lambda k: "inline128::induced_i128_pack8" in k),
        ("induced_i128u9", lambda k: "inline128::induced_i128_unpack9" in k),
        ("walk_run4", lambda k: "lanes::Walk>::run::<4>" in k),
        ("spec_walk_run4", lambda k: "lanes::SpecWalk>::run::<4>" in k),
        ("pass1_shipped", lambda k: "open::pass1_shipped" in k),
        ("pass1_slot4", lambda k: "open::pass1_slot4" in k),
    ]
    lines = ["label\tsymbol\tinsns\tframe_bytes\trsp_refs\tvzeroupper\n"]
    for label, pred in targets:
        for sym, body in sorted(funcs.items()):
            if not pred(sym):
                continue
            insns = len(body)
            frame = 0
            rsp_refs = 0
            vzero = 0
            for ln in body:
                m = re.search(r"sub\s+\$0x([0-9a-f]+),%rsp", ln)
                if m:
                    frame = max(frame, int(m.group(1), 16))
                if "%rsp" in ln:
                    rsp_refs += 1
                if "vzeroupper" in ln:
                    vzero += 1
            short_sym = sym.split("<", 1)[1].rstrip(">:") if "<" in sym else sym
            lines.append(f"{label}\t{short_sym[:85]}\t{insns}\t{frame}\t{rsp_refs}\t{vzero}\n")
    (DATA_DIR / "objdump_audit.tsv").write_text("".join(lines))
    print("\n--- OBJDUMP AUDIT ---")
    print("".join(lines))


if __name__ == "__main__":
    if "--objdump-only" in sys.argv:
        run_objdump_audit()
    else:
        run_objdump_audit()
        run_callgrind_matrix(
            [
                ("open_low_rn", ALL_ARMS),
                ("open_mid_rn", ["C1_matched", "V1_aos6", "V2b_i128u9", "V3a_gather", "V3b_spec_vec", "V4_comp_contig"]),
                ("guard_runs", ["C1_matched", "V1_aos6", "V3a_gather", "V3b_spec_vec"]),
            ],
            "callgrind_l3_2m.tsv",
        )
