#!/usr/bin/env python3
"""Exact PC-level Callgrind+Cachegrind attribution for T92 using addr2line -i and objdump.

Resolves every executed x86_64 PC inside `Kernel::induce_cells` (eager) and
`Kernel::induce_lazy` (lazy) through its full DWARF inlined call stack (`addr2line -i`),
attributing inlined `read_unaligned`/`write_unaligned`/`copy16` back to their exact call
site in `src/cells.rs` or `src/cells_lazy_induce.rs`, and auditing any register spill or
compiler-synthesized instruction (`:0`) via its disassembly.
"""

import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


def parse_callgrind_by_pc(path: Path):
    """Parse callgrind output (--dump-instr=yes) into per-(func, pc) self event totals."""
    events = []
    fn_map = {}
    cur_fn = ""
    cur_line = 0
    cur_instr = 0
    skip_next_cost = False

    fn_totals = defaultdict(lambda: [0] * 16)
    pc_totals = defaultdict(lambda: [0] * 16)

    def resolve(table, val):
        m = re.match(r"^\((\d+)\)\s*(.*)$", val)
        if m:
            idx, name = int(m.group(1)), m.group(2).strip()
            if name:
                table[idx] = name
            return table.get(idx, f"({idx})")
        return val.strip()

    def apply_pos(cur, tok):
        if tok == "*":
            return cur
        if tok.startswith("+"):
            return cur + int(tok[1:], 10)
        if tok.startswith("-"):
            return cur - int(tok[1:], 10)
        if tok.startswith("0x"):
            return int(tok, 16)
        return int(tok, 10)

    with open(path, "r", errors="replace") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("events:"):
                events = line.split(":", 1)[1].strip().split()
                continue
            if line.startswith(
                (
                    "positions:",
                    "version:",
                    "creator:",
                    "pid:",
                    "cmd:",
                    "part:",
                    "desc:",
                    "summary:",
                    "totals:",
                    "fl=",
                    "fe=",
                    "fi=",
                    "cfl=",
                    "cfi=",
                    "cfn=",
                    "ob=",
                    "cob=",
                    "jump=",
                    "jcnd=",
                )
            ):
                continue
            if line.startswith("fn="):
                cur_fn = resolve(fn_map, line.split("=", 1)[1])
                cur_line = 0
                cur_instr = 0
                skip_next_cost = False
                continue
            if line.startswith("calls="):
                skip_next_cost = True
                continue

            parts = line.split()
            if not parts:
                continue
            tok0 = parts[0]
            if tok0.startswith("0x") or tok0 == "*" or tok0.startswith(("+", "-")):
                cur_instr = apply_pos(cur_instr, tok0)
                cur_line = apply_pos(cur_line, parts[1])
                vals = [int(x) for x in parts[2:]]
            else:
                cur_line = apply_pos(cur_line, tok0)
                vals = [int(x) for x in parts[1:]]

            if skip_next_cost:
                skip_next_cost = False
                continue

            ft = fn_totals[cur_fn]
            pt = pc_totals[(cur_fn, cur_instr)]
            for i, v in enumerate(vals):
                ft[i] += v
                pt[i] += v

    return events, fn_totals, pc_totals


def resolve_pcs_addr2line(binary: Path, pcs: list[int]) -> dict[int, list[tuple[str, str, int]]]:
    """Run addr2line -i -f -e binary on all PCs; return pc -> list of (func, file, line) frames (inner to outer)."""
    if not pcs:
        return {}
    inp = "\n".join(f"0x{pc:x}" for pc in pcs) + "\n"
    # Use a sentinel between PCs by running with -a (prints 0xaddr line before each PC's frames)
    proc = subprocess.run(
        ["addr2line", "-a", "-i", "-f", "-e", str(binary)],
        input=inp,
        text=True,
        capture_output=True,
        check=True,
    )
    out = {}
    cur_pc = None
    lines = proc.stdout.splitlines()
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith("0x"):
            cur_pc = int(s, 16)
            out[cur_pc] = []
            i += 1
        else:
            fn = s
            loc = lines[i + 1].strip() if i + 1 < len(lines) else "?:0"
            i += 2
            # Parse file:line (may have ' (discriminator N)')
            loc = loc.split(" (")[0]
            if ":" in loc:
                fl, ln_s = loc.rsplit(":", 1)
                try:
                    ln = int(ln_s)
                except ValueError:
                    ln = 0
            else:
                fl, ln = loc, 0
            out[cur_pc].append((fn, fl, ln))
    return out


def disassemble_map(binary: Path) -> dict[int, str]:
    """Return pc -> disassembly string for all instructions in binary."""
    proc = subprocess.run(
        ["objdump", "-d", "--no-show-raw-insn", str(binary)],
        text=True,
        capture_output=True,
        check=True,
    )
    insns = {}
    pat = re.compile(r"^\s*([0-9a-f]+):\s+(.+)$")
    for line in proc.stdout.splitlines():
        m = pat.match(line)
        if m:
            insns[int(m.group(1), 16)] = m.group(2).strip()
    return insns


def classify_eager_frames(frames: list[tuple[str, str, int]], disasm: str) -> tuple[str, str]:
    """Classify an eager induce_cells PC from its inlined call stack (innermost -> outermost)."""
    # Find the outermost frame in src/cells.rs inside induce_cells (lines 834..1028), else inner frames
    cells_lines = [ln for _, fl, ln in frames if Path(fl).name == "cells.rs" and ln > 0]
    induce_lines = [ln for ln in cells_lines if 834 <= ln <= 1028]
    ln = induce_lines[-1] if induce_lines else (cells_lines[-1] if cells_lines else 0)

    if 877 <= ln <= 897 or ln in (909, 910, 999, 1018) or "prefetch" in disasm:
        return "prefetch", f"cells.rs:{ln}"
    if ln in (902, 906, 1002, 1021):
        return "word_load", f"cells.rs:{ln}"
    if 934 <= ln <= 951:
        return "word_construct", f"cells.rs:{ln}"
    if ln in (911, 913, 925, 926, 929, 930, 932, 971, 981, 995, 1003, 1015):
        return "geom_branch_width", f"cells.rs:{ln}"
    if (973 <= ln <= 976) or (986 <= ln <= 994) or (1005 <= ln <= 1014):
        return "geom_relink_store", f"cells.rs:{ln}"
    if ln in (
        900,
        901,
        903,
        904,
        905,
        907,
        979,
        980,
        997,
        998,
        1000,
        1001,
        1016,
        1017,
        1019,
        1020,
        1022,
    ):
        return "geom_front_pool", f"cells.rs:{ln}"
    if ln == 0:
        if "(%rsp)" in disasm:
            return "spill_loop_ctrl", f"spill:{disasm[:30]}"
        return "loop_ctrl_other", f"pc0:{disasm[:30]}"
    if 834 <= ln <= 875 or 914 <= ln <= 924:
        return "other", f"cells.rs:{ln}"
    return f"UNCLASSIFIED:{ln}", f"cells.rs:{ln}"


def classify_lazy_frames(frames: list[tuple[str, str, int]], disasm: str) -> tuple[str, str]:
    """Classify a lazy induce_lazy PC from its inlined call stack."""
    lazy_lines = [ln for _, fl, ln in frames if Path(fl).name == "cells_lazy_induce.rs" and ln > 0]
    ln = lazy_lines[-1] if lazy_lines else 0

    if ln in (110, 126, 154, 170):
        return "word_load", f"lazy:{ln}"
    if 231 <= ln <= 253:
        return "word_construct", f"lazy:{ln}"
    if ln in (202, 209, 221, 226, 227, 229, 280, 292, 303, 306, 318):
        return "geom_branch_width", f"lazy:{ln}"
    if (283 <= ln <= 286) or (294 <= ln <= 302) or (308 <= ln <= 317):
        return "geom_relink_store", f"lazy:{ln}"
    if (58 <= ln <= 197) or ln in (200, 201, 218, 219, 223, 224, 290, 291, 305, 319):
        return "geom_front_pool", f"lazy:{ln}"
    if ln == 0:
        if "(%rsp)" in disasm:
            return "spill_loop_ctrl", f"spill:{disasm[:30]}"
        return "loop_ctrl_other", f"pc0:{disasm[:30]}"
    if 1 <= ln <= 57 or 210 <= ln <= 217:
        return "other", f"lazy:{ln}"
    return f"UNCLASSIFIED:{ln}", f"lazy:{ln}"


def report(
    label: str,
    cg_path: Path,
    binary: Path,
    disasm_map: dict[int, str],
    target_sub: str,
    classifier,
    steps: int,
):
    """Print PC-level T92 attribution table for target_sub from cg_path."""
    events, fn_totals, pc_totals = parse_callgrind_by_pc(cg_path)
    ev_idx = {e: i for i, e in enumerate(events)}
    print(f"\n================ {label} ({cg_path.name}) ================")

    sorted_fns = sorted(fn_totals.items(), key=lambda kv: kv[1][0], reverse=True)
    tot_ir = sum(v[0] for _, v in sorted_fns)
    print(f"Total collected Ir: {tot_ir:,}")
    target_fn = None
    for fn, v in sorted_fns[:6]:
        ir = v[0]
        if ir == 0:
            continue
        dr, dw = v[ev_idx["Dr"]], v[ev_idx["Dw"]]
        d1m = v[ev_idx["D1mr"]] + v[ev_idx["D1mw"]]
        dlm = v[ev_idx["DLmr"]] + v[ev_idx["DLmw"]]
        bcm = v[ev_idx["Bcm"]]
        print(
            f"  {100 * ir / tot_ir:6.2f}%  Ir={ir:13,}  Dr={dr:12,}  Dw={dw:12,}  D1m={d1m:10,}  DLm={dlm:8,}  Bcm={bcm:9,}  {fn}"
        )
        if target_sub in fn and target_fn is None:
            target_fn = fn

    assert target_fn is not None, f"Function matching {target_sub} not found"
    target_pcs = [pc for (fn, pc) in pc_totals if fn == target_fn]
    frame_map = resolve_pcs_addr2line(binary, target_pcs)

    buckets = defaultdict(lambda: [0] * len(events))
    per_pc_rows = []
    for pc in target_pcs:
        v = pc_totals[(target_fn, pc)]
        dis = disasm_map.get(pc, "?")
        cat, tag = classifier(frame_map.get(pc, []), dis)
        b = buckets[cat]
        for i in range(len(events)):
            b[i] += v[i]
        per_pc_rows.append((v[0], pc, cat, tag, dis, v))

    fn_v = fn_totals[target_fn]
    d1m_den = fn_v[ev_idx["D1mr"]] + fn_v[ev_idx["D1mw"]]
    dlm_den = fn_v[ev_idx["DLmr"]] + fn_v[ev_idx["DLmw"]]
    print(f"\nFunction: {target_fn} ({len(target_pcs)} executed PCs)")
    print(
        f"Steps: {steps:,} | Ir/cut={fn_v[0] / steps:.2f} | Dr/cut={fn_v[ev_idx['Dr']] / steps:.2f} | "
        f"Dw/cut={fn_v[ev_idx['Dw']] / steps:.2f} | D1m/cut={d1m_den / steps:.3f} | "
        f"DLm/cut={dlm_den / steps:.4f} | Bcm/cut={fn_v[ev_idx['Bcm']] / steps:.4f}"
    )

    order = [
        "geom_front_pool",
        "geom_branch_width",
        "geom_relink_store",
        "word_load",
        "word_construct",
        "prefetch",
        "spill_loop_ctrl",
        "loop_ctrl_other",
        "other",
    ]
    extra = [k for k in buckets if k not in order]
    print(
        f"\n{'Bucket':20s} {'Ir':>13s} {'Ir%':>7s} {'Ir/cut':>7s} {'Dr%':>7s} {'Dw%':>7s} {'D1m%':>7s} {'DLm%':>7s} {'Bcm%':>7s}"
    )
    print("-" * 88)
    for cat in order + extra:
        if cat not in buckets:
            continue
        v = buckets[cat]

        def p(k):
            den = fn_v[ev_idx[k]]
            return 100.0 * v[ev_idx[k]] / den if den else 0.0

        d1m_num = v[ev_idx["D1mr"]] + v[ev_idx["D1mw"]]
        dlm_num = v[ev_idx["DLmr"]] + v[ev_idx["DLmw"]]
        print(
            f"{cat:20s} {v[0]:13,} {100 * v[0] / fn_v[0]:6.2f}% {v[0] / steps:7.2f} "
            f"{p('Dr'):6.2f}% {p('Dw'):6.2f}% "
            f"{100 * d1m_num / d1m_den if d1m_den else 0:6.2f}% "
            f"{100 * dlm_num / dlm_den if dlm_den else 0:6.2f}% "
            f"{p('Bcm'):6.2f}%"
        )

    def sum_cats(cats, idx):
        return sum(buckets[c][idx] for c in cats if c in buckets)

    geom_cats = ["geom_front_pool", "geom_branch_width", "geom_relink_store"]
    word_build = ["word_construct"]
    word_all = ["word_construct", "word_load"]

    g_ir = 100.0 * sum_cats(geom_cats, 0) / fn_v[0]
    wb_ir = 100.0 * sum_cats(word_build, 0) / fn_v[0]
    wa_ir = 100.0 * sum_cats(word_all, 0) / fn_v[0]
    pf_ir = 100.0 * sum_cats(["prefetch"], 0) / fn_v[0]
    sp_ir = 100.0 * sum_cats(["spill_loop_ctrl", "loop_ctrl_other"], 0) / fn_v[0]

    g_dr = 100.0 * sum_cats(geom_cats, ev_idx["Dr"]) / fn_v[ev_idx["Dr"]]
    g_dw = 100.0 * sum_cats(geom_cats, ev_idx["Dw"]) / fn_v[ev_idx["Dw"]]
    w_dr = 100.0 * sum_cats(word_all, ev_idx["Dr"]) / fn_v[ev_idx["Dr"]]
    w_dw = 100.0 * sum_cats(word_all, ev_idx["Dw"]) / fn_v[ev_idx["Dw"]]

    g_d1 = (
        100.0
        * (sum_cats(geom_cats, ev_idx["D1mr"]) + sum_cats(geom_cats, ev_idx["D1mw"]))
        / d1m_den
    )
    w_d1 = (
        100.0 * (sum_cats(word_all, ev_idx["D1mr"]) + sum_cats(word_all, ev_idx["D1mw"])) / d1m_den
    )
    pf_d1 = (
        100.0
        * (sum_cats(["prefetch"], ev_idx["D1mr"]) + sum_cats(["prefetch"], ev_idx["D1mw"]))
        / d1m_den
    )

    g_dl = (
        100.0
        * (sum_cats(geom_cats, ev_idx["DLmr"]) + sum_cats(geom_cats, ev_idx["DLmw"]))
        / dlm_den
    )
    w_dl = (
        100.0 * (sum_cats(word_all, ev_idx["DLmr"]) + sum_cats(word_all, ev_idx["DLmw"])) / dlm_den
    )

    g_bc = 100.0 * sum_cats(geom_cats, ev_idx["Bcm"]) / fn_v[ev_idx["Bcm"]]
    w_bc = 100.0 * sum_cats(word_all, ev_idx["Bcm"]) / fn_v[ev_idx["Bcm"]]

    print(f"\nT92 DECISION SPLIT ({label}):")
    print(
        f"  Geometry (front+branch+relink) : {g_ir:6.2f}% Ir | {g_dr:6.2f}% Dr | {g_dw:6.2f}% Dw | {g_d1:6.2f}% D1m | {g_dl:6.2f}% DLm | {g_bc:6.2f}% Bcm"
    )
    print(f"  Word construction (build only) : {wb_ir:6.2f}% Ir")
    print(
        f"  Word construction (+aw/bw load): {wa_ir:6.2f}% Ir | {w_dr:6.2f}% Dr | {w_dw:6.2f}% Dw | {w_d1:6.2f}% D1m | {w_dl:6.2f}% DLm | {w_bc:6.2f}% Bcm"
    )
    print(f"  Prefetch (ahead!/ahead_bottom!): {pf_ir:6.2f}% Ir | {pf_d1:6.2f}% D1m")
    print(f"  Spills & loop control (:0)     : {sp_ir:6.2f}% Ir")

    # Show top spill/loop_ctrl PCs so we can verify what they belong to!
    spills = [
        r
        for r in per_pc_rows
        if r[2] in ("spill_loop_ctrl", "loop_ctrl_other") or r[2].startswith("UNCLASSIFIED")
    ]
    spills.sort(reverse=True)
    if spills:
        print(f"\nTop 15 spill/loop_ctrl PCs (total {len(spills)} PCs):")
        for ir, pc, cat, tag, dis, v in spills[:15]:
            print(
                f"  0x{pc:x}  [{cat:16s}]  Ir={ir:11,} ({100 * ir / fn_v[0]:5.2f}%)  Dr={v[ev_idx['Dr']]:10,} Dw={v[ev_idx['Dw']]:10,}  {dis}"
            )


if __name__ == "__main__":
    binary = Path(
        "research/synthesis/cells-phase-cut-attribution/harness/target/release/cells-phase-cut-attribution"
    )
    disasm_map = disassemble_map(binary)
    report(
        "EAGER (stride-4: 49/196 Wikidata blocks)",
        Path("/tmp/cg_eager.out"),
        binary,
        disasm_map,
        "induce_cells",
        classify_eager_frames,
        5_173_263,
    )
    report(
        "LAZY (stride-4: 57/228 Wikidata blocks)",
        Path("/tmp/cg_lazy.out"),
        binary,
        disasm_map,
        "induce_lazy",
        classify_lazy_frames,
        6_484_802,
    )
