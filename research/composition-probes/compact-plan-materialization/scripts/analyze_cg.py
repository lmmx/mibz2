#!/usr/bin/env python3
"""Parse and diff callgrind .out files (totals + key Plan/Finish functions)."""
import re
import sys
from pathlib import Path

def parse_cg(path):
    events = []
    totals = {}
    funcs = {}
    cur_fn = None
    with open(path) as f:
        for line in f:
            line = line.strip()
            if line.startswith("events:"):
                events = line.split()[1:]
            elif line.startswith("totals:"):
                vals = [int(x) for x in line.split()[1:]]
                totals = dict(zip(events, vals))
            elif line.startswith("fn="):
                cur_fn = line[3:]
            elif line.startswith("cfn="):
                continue
            elif cur_fn and line and (line[0].isdigit() or line[0] == '-'):
                parts = line.split()
                if len(parts) == len(events) + 1:
                    vals = [int(x) for x in parts[1:]]
                    d = funcs.setdefault(cur_fn, [0] * len(events))
                    for i, v in enumerate(vals):
                        d[i] += v
    if not totals:
        vals = [0] * len(events)
        for d in funcs.values():
            for i, v in enumerate(d):
                vals[i] += v
        totals = dict(zip(events, vals))
    # Map funcs to dicts
    fn_map = {k: dict(zip(events, v)) for k, v in funcs.items()}
    return events, totals, fn_map

KEY_PATTERNS = [
    ("chase", r"chase_pages|run_out_u16|run_out_tag128"),
    ("capture", r"Program.*capture|program.*Program.*capture"),
    ("spell", r"spell_program_page|spell_inline_long|spell_tag128|Program.*spell"),
    ("emit", r"Program.*emit"),
    ("construct_ranks", r"construct_ranks"),
    ("induced_rank", r"induced_rank_edges|induced_out_scratch_flat|rank_nodes_from_edges"),
    ("wire", r"wire_fwd_edges"),
    ("crc", r"crc.*update"),
    ("edited_len", r"edited_length"),
    ("front_ranks", r"runs.*ranks.*attempt"),
]

def bucket_sums(fn_map, events):
    out = {k: {e: 0 for e in events} for k, _ in KEY_PATTERNS}
    for fn, vals in fn_map.items():
        for k, pat in KEY_PATTERNS:
            if re.search(pat, fn):
                for e in events:
                    out[k][e] += vals.get(e, 0)
                break
    return out

def main():
    cg_dir = Path(sys.argv[1])
    names = sys.argv[2:]
    data = {}
    for n in names:
        p = cg_dir / f"{n}.out"
        if p.exists():
            data[n] = parse_cg(p)
    if not data:
        print("no callgrind files found")
        return
    base_name = names[0]
    events, bt, bfn = data[base_name]
    bb = bucket_sums(bfn, events)
    cols = [e for e in ["Ir", "Dr", "Dw", "Bc", "Bcm"] if e in events]
    print(f"BASE: {base_name} (totals across entire process incl. warmup+1x wikidata)")
    print("  " + "  ".join(f"{e}={bt[e]:,}" for e in cols))
    print("\n--- TOTALS DELTA VS BASE ---")
    print(f"{'arm':24s} " + " ".join(f"{e:>13s} {'d%':>7s}" for e in cols))
    for n in names:
        if n not in data:
            continue
        _, t, _ = data[n]
        row = f"{n:24s} "
        for e in cols:
            pct = (t[e] - bt[e]) / bt[e] * 100.0 if bt[e] else 0.0
            row += f"{t[e]-bt[e]:+13,d} {pct:+6.2f}%"
            row += " "
        print(row)

    print("\n--- KEY FUNCTION BUCKETS (Ir / Dr / Dw / Bcm) ---")
    for k, _ in KEY_PATTERNS:
        print(f"\n[{k}]")
        for n in names:
            if n not in data:
                continue
            ev, _, fm = data[n]
            b = bucket_sums(fm, ev)[k]
            db = {e: b[e] - bb[k][e] for e in cols}
            if b.get("Ir", 0) == 0 and bb[k].get("Ir", 0) == 0:
                continue
            s = "  ".join(f"{e}={b[e]/1e6:7.2f}M({db[e]/1e6:+6.2f}M)" for e in ["Ir", "Dr", "Dw", "Bcm"] if e in cols)
            print(f"  {n:24s}: {s}")

if __name__ == "__main__":
    main()
