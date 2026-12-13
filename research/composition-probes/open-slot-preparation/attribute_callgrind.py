#!/usr/bin/env python3
"""PC-level Callgrind+Cachegrind attribution for OpenCells run formation + slot preparation.

Parses callgrind --dump-instr=yes --cache-sim=yes --branch-sim=yes output, resolves
every executed PC in runs::front and OpenCells first-pass preparation via addr2line -i -f,
and reports exact Ir, Dr, Dw, D1m, DLm, and Bcm totals per function, source line, and bucket.
"""

import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


def parse_callgrind(path: Path):
    """Parse a callgrind dump-instr file into events, per-function totals, and per-PC totals."""
    events = []
    fn_map = {}
    cur_fn = ""
    cur_instr = 0
    skip_next = False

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
                    "ob=",
                    "cob=",
                    "cfi=",
                    "jump=",
                    "jcnd=",
                )
            ):
                continue
            if line.startswith("cfn="):
                resolve(fn_map, line[4:])
                continue
            if line.startswith("calls="):
                skip_next = True
                continue
            if line.startswith("fn="):
                cur_fn = resolve(fn_map, line[3:])
                continue
            parts = line.split()
            if not parts:
                continue
            first = parts[0]
            if not (
                first == "*"
                or first.startswith("0x")
                or first.startswith("+")
                or first.startswith("-")
                or first.isdigit()
            ):
                continue
            cur_instr = apply_pos(cur_instr, first)
            if skip_next:
                skip_next = False
                continue
            counts = [int(x) for x in parts[2:]]
            ft = fn_totals[cur_fn]
            pt = pc_totals[(cur_fn, cur_instr)]
            for idx, val in enumerate(counts):
                ft[idx] += val
                pt[idx] += val
    return events, fn_totals, pc_totals


def ev_map(events):
    """Map event names to column indices."""
    return {e: i for i, e in enumerate(events)}


def fmt_row(vals, em):
    """Extract (Ir, Dr, Dw, D1m, DLm, Bcm) from an event count row."""
    ir = vals[em["Ir"]]
    dr = vals[em.get("Dr", 0)] if "Dr" in em else 0
    dw = vals[em.get("Dw", 0)] if "Dw" in em else 0
    d1m = (vals[em["D1mr"]] if "D1mr" in em else 0) + (vals[em["D1mw"]] if "D1mw" in em else 0)
    dlm = (vals[em["DLmr"]] if "DLmr" in em else 0) + (vals[em["DLmw"]] if "DLmw" in em else 0)
    bcm = (vals[em["Bcm"]] if "Bcm" in em else 0) + (vals[em["Bim"]] if "Bim" in em else 0)
    return ir, dr, dw, d1m, dlm, bcm


def resolve_pcs_addr2line(binary: Path, pcs):
    """Resolve a list of instruction addresses to inline (function, file:line) stacks."""
    if not pcs:
        return {}
    inp = "\n".join(f"0x{pc:x}" for pc in pcs) + "\n"
    proc = subprocess.run(
        ["addr2line", "-e", str(binary), "-a", "-i", "-f"],
        input=inp,
        text=True,
        capture_output=True,
        check=True,
    )
    res = {}
    cur_pc = None
    lines = proc.stdout.splitlines()
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith("0x"):
            cur_pc = int(s, 16)
            res[cur_pc] = []
            i += 1
        else:
            fn = s
            loc = lines[i + 1].strip() if i + 1 < len(lines) else "??:0"
            if cur_pc is not None:
                res[cur_pc].append((fn, loc))
            i += 2
    return res


def short_loc(loc: str) -> str:
    """Shorten a DWARF file:line path to its src/ suffix or basename."""
    if "/src/" in loc:
        return "src/" + loc.split("/src/", 1)[1]
    return Path(loc).name if "/" in loc else loc


def main():
    """Print function-level and optional line-level Callgrind attribution tables."""
    if len(sys.argv) < 3:
        print(f"Usage: {sys.argv[0]} <callgrind.out> <binary> [--detail FUNC_SUBSTR]")
        sys.exit(2)
    cg_path = Path(sys.argv[1])
    binary = Path(sys.argv[2])
    detail_filters = []
    i = 3
    while i < len(sys.argv):
        if sys.argv[i] == "--detail" and i + 1 < len(sys.argv):
            detail_filters.append(sys.argv[i + 1])
            i += 2
        else:
            i += 1

    events, fn_totals, pc_totals = parse_callgrind(cg_path)
    em = ev_map(events)
    tot_ir = sum(v[em["Ir"]] for v in fn_totals.values())
    tot_dr = sum(v[em["Dr"]] for v in fn_totals.values()) if "Dr" in em else 0
    tot_dw = sum(v[em["Dw"]] for v in fn_totals.values()) if "Dw" in em else 0
    tot_d1m = sum(fmt_row(v, em)[3] for v in fn_totals.values())
    tot_dlm = sum(fmt_row(v, em)[4] for v in fn_totals.values())
    tot_bcm = sum(fmt_row(v, em)[5] for v in fn_totals.values())

    print(
        f"TOTAL: Ir={tot_ir:,} Dr={tot_dr:,} Dw={tot_dw:,} D1m={tot_d1m:,} DLm={tot_dlm:,} Bcm={tot_bcm:,}"
    )
    print("\n=== FUNCTION BREAKDOWN (>= 0.05% Ir) ===")
    print(
        f"{'%Ir':>6} {'Ir':>13} {'Dr':>12} {'Dw':>12} {'D1m':>10} {'DLm':>9} {'Bcm':>10}  Function"
    )
    for fn, vals in sorted(fn_totals.items(), key=lambda kv: kv[1][em["Ir"]], reverse=True):
        ir, dr, dw, d1m, dlm, bcm = fmt_row(vals, em)
        pct = 100.0 * ir / tot_ir if tot_ir else 0.0
        if pct < 0.05:
            continue
        print(f"{pct:6.2f} {ir:13,} {dr:12,} {dw:12,} {d1m:10,} {dlm:9,} {bcm:10,}  {fn}")

    for flt in detail_filters:
        matched_pcs = [
            (fn, pc, vals)
            for (fn, pc), vals in pc_totals.items()
            if flt in fn and vals[em["Ir"]] > 0
        ]
        pcs = sorted({pc for _, pc, _ in matched_pcs})
        resolved = resolve_pcs_addr2line(binary, pcs)
        by_loc = defaultdict(lambda: [0] * 6)
        for _fn, pc, vals in matched_pcs:
            stack = resolved.get(pc, [])
            chosen = None
            for _sfn, sloc in stack:
                if "/src/" in sloc and not sloc.endswith(":0"):
                    chosen = short_loc(sloc)
                    break
            if chosen is None:
                for _sfn, sloc in stack:
                    if "/src/" in sloc:
                        chosen = short_loc(sloc)
                        break
            if chosen is None and stack:
                chosen = f"{stack[0][0]}@{short_loc(stack[0][1])}"
            if chosen is None:
                chosen = f"0x{pc:x}"
            r = fmt_row(vals, em)
            acc = by_loc[chosen]
            for k in range(6):
                acc[k] += r[k]
        sub_ir = sum(v[0] for v in by_loc.values())
        print(f"\n=== LINE DETAIL for '{flt}' (Ir={sub_ir:,}) ===")
        print(f"{'%Sub':>6} {'Ir':>12} {'Dr':>11} {'Dw':>11} {'D1m':>9} {'Bcm':>9}  Source")
        for loc, v in sorted(by_loc.items(), key=lambda kv: kv[1][0], reverse=True):
            pct = 100.0 * v[0] / sub_ir if sub_ir else 0.0
            if pct < 0.2:
                continue
            print(f"{pct:6.2f} {v[0]:12,} {v[1]:11,} {v[2]:11,} {v[3]:9,} {v[5]:9,}  {loc}")


if __name__ == "__main__":
    main()
