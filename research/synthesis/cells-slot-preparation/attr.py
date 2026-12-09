#!/usr/bin/env python3
"""Exact PC-level Callgrind+Cachegrind attribution for T98 Cells slot preparation.

Parses valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --dump-instr=yes
output and splits Kernel::slots / Kernel::slots_lazy into the 5 T98 buckets:
  1. counts_and_primary    (Pass 1 / census: per-byte counts, primary-row location, validation)
  2. record_merging        (Pass 2: record loads, primary-run check, same-byte merge loop)
  3. slot_stores           (Pass 2: bucket cursor, top/bottom slot or entry/tby stores, mark/sentinels)
  4. fixed_setup           (entry gates, layout math, 256B alphabet, canaries, prefix sum, lazy nt[256])
  5. buffer_growth_zeroing (self.buf realloc+zero, out.resize zeroing, and their callees: memset/alloc)
Plus separate reporting of upstream producer `front_avx2_baseline` / `front_scalar_baseline`
and any remaining functions (`induce_*`, `write_owned`).
"""

import re
import subprocess
import sys
from collections import defaultdict


def parse_subpos(tok: str, cur: int) -> int:
    """Resolve a Callgrind delta/subposition token against the current position."""
    if tok == "*":
        return cur
    if tok.startswith("+"):
        return cur + int(tok[1:], 0)
    if tok.startswith("-"):
        return cur - int(tok[1:], 0)
    return int(tok, 0)


def parse_callgrind(path: str):
    """Parse a Callgrind dump file into events, self totals, PC costs, and call costs."""
    events = []
    pos_specs = []
    fn_names = {}
    fl_names = {}
    cur_fl = ""
    cur_fn = ""
    cur_cfl = ""
    cur_cfn = ""
    in_call = False
    pos = []

    self_fn = defaultdict(lambda: [0] * len(events))
    pc_costs = defaultdict(lambda: [0] * len(events))
    call_costs = defaultdict(lambda: [0] * len(events))

    def resolve(table, val):
        m = re.match(r"^\((\d+)\)\s*(.*)$", val)
        if m:
            idx, name = int(m.group(1)), m.group(2)
            if name:
                table[idx] = name
            return table.get(idx, f"({idx})")
        return val

    with open(path, "r", encoding="utf-8", errors="replace") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("positions:"):
                pos_specs = line.split(":", 1)[1].strip().split()
                pos = [0] * len(pos_specs)
                continue
            if line.startswith("events:"):
                events = line.split(":", 1)[1].strip().split()
                self_fn = defaultdict(lambda: [0] * len(events))
                pc_costs = defaultdict(lambda: [0] * len(events))
                call_costs = defaultdict(lambda: [0] * len(events))
                continue
            if line.startswith(
                (
                    "version:",
                    "creator:",
                    "pid:",
                    "cmd:",
                    "part:",
                    "desc:",
                    "totals:",
                    "summary:",
                )
            ):
                continue
            if line.startswith("ob=") or line.startswith("cob="):
                continue
            if line.startswith("fl=") or line.startswith("fi=") or line.startswith("fe="):
                cur_fl = resolve(fl_names, line.split("=", 1)[1])
                continue
            if line.startswith("fn="):
                cur_fn = resolve(fn_names, line.split("=", 1)[1])
                pos = [0] * len(pos_specs)
                in_call = False
                continue
            if line.startswith("cfl="):
                cur_cfl = resolve(fl_names, line.split("=", 1)[1])
                continue
            if line.startswith("cfn="):
                cur_cfn = resolve(fn_names, line.split("=", 1)[1])
                continue
            if line.startswith("calls="):
                in_call = True
                continue
            if line.startswith(("jump=", "jcnd=")):
                continue

            parts = line.split()
            if len(parts) < len(pos_specs) + 1:
                continue
            for i in range(len(pos_specs)):
                pos[i] = parse_subpos(parts[i], pos[i])
            vals = [int(x) for x in parts[len(pos_specs) :]]
            while len(vals) < len(events):
                vals.append(0)

            addr = pos[0] if "instr" in pos_specs else 0
            src_line = pos[1] if len(pos) > 1 and "line" in pos_specs else 0

            if in_call:
                key = (cur_fn, src_line, cur_cfn)
                acc = call_costs[key]
                for i, v in enumerate(vals):
                    acc[i] += v
                in_call = False
            else:
                acc_fn = self_fn[cur_fn]
                acc_pc = pc_costs[(cur_fn, addr, src_line)]
                for i, v in enumerate(vals):
                    acc_fn[i] += v
                    acc_pc[i] += v

    _ = (cur_fl, cur_cfl)
    return events, self_fn, pc_costs, call_costs


def addr2line_batch(binary: str, addrs: list[int]) -> dict[int, list[tuple[str, str, int]]]:
    """Resolve a list of instruction addresses to inline frame stacks via addr2line."""
    if not addrs:
        return {}
    hex_addrs = [hex(a) for a in addrs]
    out = subprocess.check_output(
        ["addr2line", "-e", binary, "-a", "-i", "-f", "-s"],
        input="\n".join(hex_addrs) + "\n",
        text=True,
    )
    res: dict[int, list[tuple[str, str, int]]] = {}
    cur_addr = None
    lines = out.splitlines()
    i = 0
    while i < len(lines):
        s = lines[i].strip()
        if s.startswith("0x"):
            cur_addr = int(s, 16)
            res[cur_addr] = []
            i += 1
        else:
            fn = s
            loc = lines[i + 1].strip() if i + 1 < len(lines) else "?:0"
            i += 2
            file_part, _, line_part = loc.rpartition(":")
            line_part = line_part.split()[0]
            try:
                lno = int(line_part)
            except ValueError:
                lno = 0
            if cur_addr is not None:
                res[cur_addr].append((fn, file_part, lno))
    return res


def classify_cells_mirror_line(lno: int, fn_kind: str) -> str:
    """Map a source line in cells_mirror.rs to one of the five T98 attribution buckets."""
    if fn_kind == "census":
        if 175 <= lno <= 185:
            return "fixed_setup"
        if 186 <= lno <= 232:
            return "counts_and_primary"
        return "fixed_setup"

    if fn_kind == "slots":
        if 266 <= lno <= 285:
            return "fixed_setup"
        if 286 <= lno <= 317:
            return "counts_and_primary"
        if 318 <= lno <= 340:
            return "fixed_setup"
        if 341 <= lno <= 347:
            return "buffer_growth_zeroing"
        if 348 <= lno <= 369:
            return "fixed_setup"
        if 371 <= lno <= 387:
            return "slot_stores"
        if 388 <= lno <= 391:
            return "record_merging"
        if 392 <= lno <= 400:
            if lno == 397:
                return "slot_stores"
            return "record_merging"
        if 401 <= lno <= 411:
            return "record_merging"
        if 412 <= lno <= 416:
            return "slot_stores"
        if 417 <= lno <= 418:
            return "fixed_setup"
        return "unclassified"

    if fn_kind == "slots_lazy":
        if 421 <= lno <= 432:
            return "fixed_setup"
        if 433 <= lno <= 441:
            return "counts_and_primary"
        if 442 <= lno <= 468:
            return "fixed_setup"
        if 469 <= lno <= 475:
            return "buffer_growth_zeroing"
        if 476 <= lno <= 496:
            return "fixed_setup"
        if 497 <= lno <= 507:
            return "slot_stores"
        if 508 <= lno <= 529:
            return "record_merging"
        if lno == 530:
            return "slot_stores"
        if 531 <= lno <= 545:
            return "fixed_setup"
        return "unclassified"

    return "unclassified"


def pick_cells_mirror_frame(frames: list[tuple[str, str, int]], fn_kind: str) -> int:
    """Select the relevant cells_mirror.rs line from an inline frame stack."""
    if fn_kind == "slots_lazy":
        for _, fl, lno in frames:
            if fl == "cells_mirror.rs" and 170 <= lno <= 235:
                return lno
    lo, hi = {
        "census": (170, 235),
        "slots": (265, 419),
        "slots_lazy": (420, 546),
    }[fn_kind]
    for _, fl, lno in frames:
        if fl == "cells_mirror.rs" and lo <= lno <= hi:
            return lno
    return 0


def fmt_row(name, v, idx, denom_ir, letters):
    """Format a single attribution bucket row with per-letter Ir and cache/branch counts."""
    ir = v[idx["Ir"]]
    dr = v[idx["Dr"]]
    dw = v[idx["Dw"]]
    d1m = v[idx["D1mr"]] + v[idx["D1mw"]]
    dlm = v[idx["DLmr"]] + v[idx["DLmw"]]
    bc = v[idx["Bc"]]
    bcm = v[idx["Bcm"]]
    pct = 100.0 * ir / denom_ir if denom_ir else 0.0
    per_l = ir / letters if letters else 0.0
    return (
        f"{name:24s}  Ir={ir:12,d} ({pct:5.2f}%)  Ir/L={per_l:6.2f}  "
        f"Dr={dr:11,d}  Dw={dw:11,d}  D1m={d1m:9,d}  DLm={dlm:8,d}  Bc={bc:10,d}  Bcm={bcm:8,d}"
    )


def main():
    """CLI entry point for T98 Callgrind 5-bucket attribution."""
    if len(sys.argv) < 4:
        print("Usage: attr.py <binary> <callgrind.out> <letters> [recs]")
        sys.exit(2)
    binary = sys.argv[1]
    cg_path = sys.argv[2]
    letters = int(sys.argv[3])
    recs = int(sys.argv[4]) if len(sys.argv) > 4 else letters

    events, self_fn, pc_costs, call_costs = parse_callgrind(cg_path)
    idx = {e: i for i, e in enumerate(events)}
    ne = len(events)

    total = [0] * ne
    for v in self_fn.values():
        for i in range(ne):
            total[i] += v[i]

    print(f"=== CALLGRIND SUMMARY: {cg_path} (letters={letters:,d}, recs={recs:,d}) ===")
    print(f"Total Ir={total[idx['Ir']]:,d}  Dr={total[idx['Dr']]:,d}  Dw={total[idx['Dw']]:,d}")
    print("\nTop functions (self):")
    for fn, v in sorted(self_fn.items(), key=lambda kv: -kv[1][idx["Ir"]])[:12]:
        if v[idx["Ir"]] == 0:
            continue
        short = fn if len(fn) <= 72 else fn[:69] + "..."
        print(
            f"  {100.0 * v[idx['Ir']] / total[idx['Ir']]:6.2f}%  Ir={v[idx['Ir']]:12,d}  "
            f"Dr={v[idx['Dr']]:11,d}  Dw={v[idx['Dw']]:11,d}  "
            f"D1m={v[idx['D1mr']] + v[idx['D1mw']]:9,d}  DLm={v[idx['DLmr']] + v[idx['DLmw']]:8,d}  "
            f"Bcm={v[idx['Bcm']]:8,d}  {short}"
        )

    target_fns = []
    for fn in self_fn:
        if "slots_baseline" in fn:
            target_fns.append((fn, "slots"))
        elif "slots_lazy_baseline" in fn:
            target_fns.append((fn, "slots_lazy"))
        elif "cells_mirror::census" in fn:
            target_fns.append((fn, "census"))

    addrs = sorted(
        {
            addr
            for (fn, addr, _), v in pc_costs.items()
            if any(fn == tf for tf, _ in target_fns) and v[idx["Ir"]] > 0
        }
    )
    a2l = addr2line_batch(binary, addrs)

    # First pass: determine direct bucket for every PC, and build address->bucket map for line=0 fallback
    pc_direct = {}
    for fn, kind in target_fns:
        fn_addrs = sorted(
            {addr for (f, addr, _), v in pc_costs.items() if f == fn and v[idx["Ir"]] > 0}
        )
        labeled = []
        for addr in fn_addrs:
            frames = a2l.get(addr, [])
            lno = pick_cells_mirror_frame(frames, kind)
            b = "unclassified"
            if lno > 0:
                if kind == "slots_lazy" and 170 <= lno <= 235:
                    b = classify_cells_mirror_line(lno, "census")
                else:
                    b = classify_cells_mirror_line(lno, kind)
            else:
                joined = " ".join(f"{f}:{fl}:{ln}" for f, fl, ln in frames)
                if any(k in joined for k in ("raw_vec", "vec", "alloc", "slice", "memset")):
                    b = "buffer_growth_zeroing"
            pc_direct[(fn, addr)] = (b, lno)
            if b != "unclassified":
                labeled.append((addr, b))
        # Resolve line=0 PCs to nearest following labeled PC (compiler places movzwl/inc/nop right before labeled op)
        # or preceding if at end of function
        for addr in fn_addrs:
            b, lno = pc_direct[(fn, addr)]
            if b == "unclassified" and labeled:
                nxt = next((lb for la, lb in labeled if la > addr), None)
                prv = next((lb for la, lb in reversed(labeled) if la < addr), None)
                resolved = nxt if nxt is not None else prv
                pc_direct[(fn, addr)] = (resolved, -1)

    buckets = defaultdict(lambda: [0] * ne)
    fallback_pcs = []

    for (fn, addr, cg_line), v in pc_costs.items():
        if v[idx["Ir"]] == 0:
            continue
        match_kind = None
        for tf, kind in target_fns:
            if fn == tf:
                match_kind = kind
                break
        if match_kind is None:
            continue
        b, lno = pc_direct.get((fn, addr), ("unclassified", 0))
        if lno == -1 and v[idx["Ir"]] >= 1000:
            fallback_pcs.append((addr, b, v[idx["Ir"]]))
        for i in range(ne):
            buckets[b][i] += v[i]

    callee_summary = defaultdict(lambda: [0] * ne)
    for (caller_fn, caller_line, callee_fn), v in call_costs.items():
        match_kind = None
        for tf, kind in target_fns:
            if caller_fn == tf:
                match_kind = kind
                break
        if match_kind is None:
            continue
        if any(callee_fn == tf for tf, _ in target_fns):
            continue
        if any(
            k in callee_fn
            for k in (
                "memset",
                "alloc",
                "realloc",
                "dealloc",
                "grow",
                "reserve",
                "RawVec",
                "from_elem",
                "extend_with",
                "free",
                "malloc",
                "calloc",
                "mmap",
                "munmap",
                "cfree",
                "Vec",
            )
        ):
            b = "buffer_growth_zeroing"
        else:
            b = classify_cells_mirror_line(caller_line, match_kind)
            if b == "unclassified":
                b = "buffer_growth_zeroing"
        for i in range(ne):
            buckets[b][i] += v[i]
            callee_summary[(b, callee_fn)][i] += v[i]

    slot_tot = [0] * ne
    for b, v in buckets.items():
        for i in range(ne):
            slot_tot[i] += v[i]

    print(f"\n=== SLOT-PREP 5-BUCKET ATTRIBUTION (inclusive of buffer/memset callees) ===")
    print(fmt_row("TOTAL slot_prep", slot_tot, idx, slot_tot[idx["Ir"]], letters))
    print("-" * 135)
    for b in [
        "counts_and_primary",
        "record_merging",
        "slot_stores",
        "fixed_setup",
        "buffer_growth_zeroing",
        "unclassified",
    ]:
        if b in buckets and buckets[b][idx["Ir"]] > 0:
            print(fmt_row(b, buckets[b], idx, slot_tot[idx["Ir"]], letters))

    if callee_summary:
        print("\nInclusive callees charged to slot_prep:")
        for (b, cfn), v in sorted(callee_summary.items(), key=lambda kv: -kv[1][idx["Ir"]]):
            if v[idx["Ir"]] > 0:
                print(
                    f"  [{b:21s}] Ir={v[idx['Ir']]:11,d}  Dr={v[idx['Dr']]:10,d}  "
                    f"Dw={v[idx['Dw']]:10,d}  D1m={v[idx['D1mr']] + v[idx['D1mw']]:8,d}  {cfn[:60]}"
                )

    if fallback_pcs:
        print(f"\nline=0 PCs resolved via adjacent basic-block PC (Ir >= 1000):")
        for addr, b, ir in sorted(fallback_pcs, key=lambda x: -x[2]):
            print(f"  {hex(addr)} -> {b:22s} Ir={ir:,d}")

    front_tot = [0] * ne
    for fn, v in self_fn.items():
        if "front_avx2_baseline" in fn or "front_scalar_baseline" in fn or "front_baseline" in fn:
            for i in range(ne):
                front_tot[i] += v[i]
    for (caller_fn, _, callee_fn), v in call_costs.items():
        if "front_avx2_baseline" in caller_fn or "front_scalar_baseline" in caller_fn:
            if not any(
                k in callee_fn
                for k in ("front_avx2_baseline", "front_scalar_baseline", "front_baseline")
            ):
                for i in range(ne):
                    front_tot[i] += v[i]

    joint = [front_tot[i] + slot_tot[i] for i in range(ne)]
    print(f"\n=== JOINT (front + slot_prep) SUMMARY (letters={letters:,d}) ===")
    print(fmt_row("front (producer)", front_tot, idx, joint[idx["Ir"]], letters))
    print(fmt_row("slot_prep (consumer)", slot_tot, idx, joint[idx["Ir"]], letters))
    print(fmt_row("JOINT front+slot_prep", joint, idx, joint[idx["Ir"]], letters))


if __name__ == "__main__":
    main()
