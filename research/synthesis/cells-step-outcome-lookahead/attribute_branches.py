#!/usr/bin/env python3
"""Exact PC-level Callgrind branch attribution for T96 (`cells-step-outcome-lookahead`).

Parses `valgrind --tool=callgrind --dump-instr=yes --branch-sim=yes` output, resolves every
conditional/indirect branch PC inside a target `induce_*` function via `addr2line -a -i -f`
and `objdump -d`, prints exact per-PC and per-source-line `Bc`/`Bcm` tables, and emits TSVs.
"""

import argparse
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

    fn_totals = defaultdict(list)
    pc_totals = defaultdict(list)

    def ensure_len(lst, n):
        if len(lst) < n:
            lst.extend([0] * (n - len(lst)))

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
                    "ob=",
                    "cob=",
                    "jump=",
                    "jcnd=",
                )
            ):
                continue
            if line.startswith("cfn="):
                resolve(fn_map, line.split("=", 1)[1])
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

            n = len(events)
            ft = fn_totals[cur_fn]
            ensure_len(ft, n)
            pt = pc_totals[(cur_fn, cur_instr)]
            ensure_len(pt, n)
            for i, v in enumerate(vals):
                ft[i] += v
                pt[i] += v

    return events, fn_totals, pc_totals


def resolve_pcs_addr2line(binary: Path, pcs: list[int]):
    """Resolve PCs via DWARF addr2line -i into per-PC (func, file, line) frames."""
    if not pcs:
        return {}
    inp = "\n".join(f"0x{pc:x}" for pc in pcs) + "\n"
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


def disassemble_range(binary: Path, min_pc: int, max_pc: int) -> dict[int, str]:
    """Disassemble binary instructions over [min_pc-32, max_pc+32) into a PC -> mnemonic map."""
    proc = subprocess.run(
        [
            "objdump",
            "-d",
            "--no-show-raw-insn",
            f"--start-address=0x{max(0, min_pc - 32):x}",
            f"--stop-address=0x{max_pc + 32:x}",
            str(binary),
        ],
        text=True,
        capture_output=True,
        check=True,
    )
    insns = {}
    pat = re.compile(r"^\s*([0-9a-fA-F]+):\s+(.*)$")
    for line in proc.stdout.splitlines():
        m = pat.match(line)
        if m:
            insns[int(m.group(1), 16)] = " ".join(m.group(2).split())
    return insns


def load_source_line(file_path: str, line_no: int, cache: dict[str, list[str]]) -> str:
    """Return the stripped source text at 1-indexed line_no from file_path."""
    if not file_path or file_path == "?" or line_no <= 0:
        return ""
    if file_path not in cache:
        p = Path(file_path)
        if p.exists():
            cache[file_path] = p.read_text(errors="replace").splitlines()
        else:
            cache[file_path] = []
    lines = cache[file_path]
    if 1 <= line_no <= len(lines):
        return lines[line_no - 1].strip()
    return ""


def main():
    """CLI entry point for PC-level Callgrind branch attribution."""
    ap = argparse.ArgumentParser()
    ap.add_argument("binary", type=Path)
    ap.add_argument("callgrind_out", type=Path)
    ap.add_argument("--fn-substr", default="induce_")
    ap.add_argument("--tsv", type=Path, default=None)
    args = ap.parse_args()

    events, fn_totals, pc_totals = parse_callgrind_by_pc(args.callgrind_out)
    idx = {name: i for i, name in enumerate(events)}

    matched_fns = [fn for fn in fn_totals if args.fn_substr in fn]
    if not matched_fns:
        print(f"No function matching '{args.fn_substr}'. Available:", file=sys.stderr)
        for fn, vals in sorted(fn_totals.items(), key=lambda kv: -kv[1][idx["Ir"]])[:15]:
            print(f"  {vals[idx['Ir']]:12d}  {fn}", file=sys.stderr)
        sys.exit(1)

    # Pick the highest-Ir matching function
    target_fn = max(matched_fns, key=lambda fn: fn_totals[fn][idx["Ir"]])
    ft = fn_totals[target_fn]

    def get(v, name):
        return v[idx[name]] if name in idx else 0

    print(f"Function: {target_fn}")
    print(
        "Totals: "
        + " ".join(
            f"{k}={get(ft, k)}"
            for k in ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"]
            if k in idx
        )
    )

    branch_pcs = []
    for (fn, pc), vals in pc_totals.items():
        if fn != target_fn:
            continue
        bc = get(vals, "Bc")
        bcm = get(vals, "Bcm")
        bi = get(vals, "Bi")
        bim = get(vals, "Bim")
        if bc > 0 or bcm > 0 or bi > 0 or bim > 0:
            branch_pcs.append((pc, vals))

    pcs = [pc for pc, _ in branch_pcs]
    a2l = resolve_pcs_addr2line(args.binary, pcs)
    insns = disassemble_range(args.binary, min(pcs), max(pcs)) if pcs else {}
    src_cache: dict[str, list[str]] = {}

    tot_bc = get(ft, "Bc")
    tot_bcm = get(ft, "Bcm")
    tot_bi = get(ft, "Bi")
    tot_bim = get(ft, "Bim")

    rows = []
    for pc, vals in sorted(branch_pcs, key=lambda kv: (-get(kv[1], "Bcm"), -get(kv[1], "Bc"))):
        bc = get(vals, "Bc")
        bcm = get(vals, "Bcm")
        bi = get(vals, "Bi")
        bim = get(vals, "Bim")
        frames = a2l.get(pc, [])
        # Prefer the outermost frame inside our probe .rs file, fallback to inner
        chosen = frames[-1] if frames else ("?", "?", 0)
        for fr in frames:
            if fr[1].endswith(".rs"):
                chosen = fr
                break
        _, fl, ln = chosen
        src = load_source_line(fl, ln, src_cache)
        fl_short = Path(fl).name if fl != "?" else "?"
        asm = insns.get(pc, "?")
        rate = (100.0 * bcm / bc) if bc > 0 else 0.0
        share = (100.0 * bcm / tot_bcm) if tot_bcm > 0 else 0.0
        rows.append((pc, asm, fl_short, ln, bc, bcm, rate, share, bi, bim, src))

    print(
        f"\nBranch PCs ({len(rows)} total; Bc={tot_bc}, Bcm={tot_bcm} [{100.0 * tot_bcm / max(1, tot_bc):.2f}%], Bi={tot_bi}, Bim={tot_bim}):"
    )
    print(
        f"{'PC':>10} {'Bc':>11} {'Bcm':>10} {'Rate%':>6} {'Bcm%':>6}  {'File:Line':<16} {'Asm':<32}  Source"
    )
    for pc, asm, fl_short, ln, bc, bcm, rate, share, bi, bim, src in rows:
        print(
            f"0x{pc:08x} {bc:11d} {bcm:10d} {rate:5.2f}% {share:5.2f}%  {fl_short}:{ln:<10} {asm:<32}  {src}"
        )

    if args.tsv:
        args.tsv.parent.mkdir(parents=True, exist_ok=True)
        with open(args.tsv, "w") as f:
            f.write("pc\tasm\tfile\tline\tbc\tbcm\trate_pct\tbcm_share_pct\tbi\tbim\tsource\n")
            for pc, asm, fl_short, ln, bc, bcm, rate, share, bi, bim, src in rows:
                f.write(
                    f"0x{pc:x}\t{asm}\t{fl_short}\t{ln}\t{bc}\t{bcm}\t{rate:.4f}\t{share:.4f}\t{bi}\t{bim}\t{src}\n"
                )


if __name__ == "__main__":
    main()
