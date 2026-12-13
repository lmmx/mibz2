#!/usr/bin/env python3
"""Parse Callgrind+Cachegrind output files into per-function and per-letter tables."""

import re
import sys
from collections import defaultdict
from pathlib import Path


def parse_callgrind(path: Path):
    events = []
    fn_names = {}
    self_totals = defaultdict(lambda: [0] * 32)
    cur_fn = None
    in_call = False
    summary = None

    with path.open("r", encoding="utf-8", errors="replace") as f:
        for raw in f:
            line = raw.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("events:"):
                events = line.split(":", 1)[1].strip().split()
                continue
            if line.startswith("summary:"):
                summary = [int(x) for x in line.split(":", 1)[1].strip().split()]
                continue
            if line.startswith("fn="):
                rest = line[3:]
                m = re.match(r"^\((\d+)\)\s*(.*)$", rest)
                if m:
                    fid = int(m.group(1))
                    name = m.group(2).strip()
                    if name:
                        fn_names[fid] = name
                    cur_fn = fn_names.get(fid, f"fn_{fid}")
                else:
                    cur_fn = rest
                in_call = False
                continue
            if line.startswith(("cfn=", "calls=")):
                if line.startswith("cfn="):
                    rest = line[4:]
                    m = re.match(r"^\((\d+)\)\s*(.*)$", rest)
                    if m and m.group(2).strip():
                        fn_names[int(m.group(1))] = m.group(2).strip()
                in_call = True
                continue
            if line.startswith(("fl=", "fi=", "fe=", "cfl=", "cfi=", "ob=", "cob=", "jcnd=", "jump=")):
                continue
            # Cost line: position(s) followed by event counts
            if cur_fn is None or in_call:
                # Reset in_call after the inclusive cost line of a call
                if in_call and (line[0].isdigit() or line[0] in "*+-"):
                    in_call = False
                continue
            if line[0].isdigit() or line[0] in "*+-":
                parts = line.split()
                if len(parts) > 1:
                    vals = []
                    for tok in parts[1:]:
                        if tok.isdigit():
                            vals.append(int(tok))
                        else:
                            vals = []
                    acc = self_totals[cur_fn]
                    for idx_i, v in enumerate(vals):
                        acc[idx_i] += v

    idx = {e: i for i, e in enumerate(events)}
    def get_metrics(arr):
        def g(k):
            i = idx.get(k)
            return arr[i] if (i is not None and i < len(arr)) else 0
        return {
            "Ir": g("Ir"),
            "Dr": g("Dr"),
            "Dw": g("Dw"),
            "D1m": g("D1mr") + g("D1mw"),
            "DLm": g("DLmr") + g("DLmw"),
            "Bc": g("Bc") + g("Bi"),
            "Bcm": g("Bcm") + g("Bim"),
        }

    fn_metrics = {k: get_metrics(v) for k, v in self_totals.items()}
    tot = get_metrics(summary) if summary else {
        k: sum(m[k] for m in fn_metrics.values())
        for k in ["Ir", "Dr", "Dw", "D1m", "DLm", "Bc", "Bcm"]
    }
    return tot, fn_metrics


def short_name(name: str) -> str:
    # Demangle-ish cleanup
    name = re.sub(r"cells_slot_consumer_fastpath::", "", name)
    name = re.sub(r"mibz2::runs::", "runs::", name)
    return name


def report(path: Path, letters: int):
    tot, fns = parse_callgrind(path)
    print(f"=== {path.name} (letters={letters:,}) ===")
    print(
        f"TOTAL: Ir={tot['Ir']:,} ({tot['Ir']/letters:.2f}/L) | "
        f"Dr={tot['Dr']:,} ({tot['Dr']/letters:.2f}/L) | "
        f"Dw={tot['Dw']:,} ({tot['Dw']/letters:.2f}/L) | "
        f"D1m={tot['D1m']:,} ({tot['D1m']/letters:.4f}/L) | "
        f"DLm={tot['DLm']:,} | "
        f"Bc={tot['Bc']:,} ({tot['Bc']/letters:.2f}/L) | "
        f"Bcm={tot['Bcm']:,} ({tot['Bcm']/letters:.4f}/L)"
    )
    items = sorted(fns.items(), key=lambda kv: kv[1]["Ir"], reverse=True)
    for name, m in items:
        if m["Ir"] == 0:
            continue
        pct = 100.0 * m["Ir"] / max(tot["Ir"], 1)
        if pct < 0.05 and "s2u_injective" not in name and "attr_" not in name and "consume_127" not in name:
            continue
        print(
            f"  {pct:6.2f}% | Ir={m['Ir']:11,} ({m['Ir']/letters:6.2f}/L) | "
            f"Dr={m['Dr']:10,} | Dw={m['Dw']:10,} | "
            f"D1m={m['D1m']:8,} | DLm={m['DLm']:6,} | "
            f"Bcm={m['Bcm']:8,} | {short_name(name)}"
        )


def main():
    cg_dir = Path(sys.argv[1])
    # Exact stride-4 letter counts on eager (50/198 blocks) and lazy (57/228 blocks)
    # Will be passed or auto-detected if provided
    eager_letters = int(sys.argv[2])
    lazy_letters = int(sys.argv[3])
    for mode, letters in [("eager", eager_letters), ("lazy", lazy_letters)]:
        for arm in ["attr", "c0", "c1", "c2", "mergefloor"]:
            p = cg_dir / f"{mode}_{arm}.out"
            if p.exists() and p.stat().st_size > 100:
                report(p, letters)
                print()


if __name__ == "__main__":
    main()
