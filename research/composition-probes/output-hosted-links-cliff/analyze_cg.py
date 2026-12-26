#!/usr/bin/env python3
"""Parse raw Cachegrind outputs across arms and cache geometries (256K / 2M / 16M).

Produces exact per-arm totals, 2M-16M cliff deltas, x4-scaled MB deltas, and top
per-function cliff diffs.
"""
import json
import sys
from pathlib import Path


def parse_raw_cg(path: Path) -> dict:
    hdr = None
    fn = ""
    out = {}
    with open(path) as f:
        for line in f:
            if line.startswith("events:"):
                hdr = line.split()[1:]
            elif line.startswith("fn="):
                fn = line[3:].strip()
            elif line.startswith("summary:"):
                out["__TOTAL__"] = dict(zip(hdr, map(int, line.split()[1:])))
            elif line and line[0].isdigit():
                vals = list(map(int, line.split()[1:]))
                d = out.setdefault(fn, [0] * len(hdr))
                for i, v in enumerate(vals):
                    d[i] += v
    tot = out.pop("__TOTAL__")
    res = {"__TOTAL__": tot}
    for k, v in out.items():
        res[k] = dict(zip(hdr, v))
    return res


def main() -> None:
    cg_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/tmp/oc-work/cg")
    arms = sys.argv[2:] if len(sys.argv) > 2 else ["stock", "a2", "b2v9", "lb64", "a2-b2v9", "a2-lb64", "host-a2-b2v9"]
    loaded = {}
    for arm in arms:
        for sz in ("2m", "16m", "256k"):
            p = cg_dir / f"{arm}-{sz}.out"
            if p.exists():
                loaded[(arm, sz)] = parse_raw_cg(p)

    # Note: 1 line = 64 B; x4 corpus = 4x x1 lines = 256 B per x1 line.
    B_X4 = 256.0 / 1e6  # MB per x1 line (decimal MB)
    print(f"{'arm':14} {'Ir(2M)':>13} {'D1(2M)':>11} {'2M_mr':>9} {'2M_mw':>10} {'16M_mr':>9} {'16M_mw':>10} {'cliff_mw':>10} {'d2M_MBx4':>9}")
    stock_2m = loaded[("stock", "2m")]["__TOTAL__"]
    summary = {}
    for arm in arms:
        if (arm, "2m") not in loaded or (arm, "16m") not in loaded:
            continue
        t2 = loaded[(arm, "2m")]["__TOTAL__"]
        t16 = loaded[(arm, "16m")]["__TOTAL__"]
        cliff_mw = t2["DLmw"] - t16["DLmw"]
        cliff_mr = t2["DLmr"] - t16["DLmr"]
        d2m_tot = (t2["DLmr"] + t2["DLmw"]) - (stock_2m["DLmr"] + stock_2m["DLmw"])
        d2m_mb = d2m_tot * B_X4
        d1_2m = t2["D1mr"] + t2["D1mw"]
        print(
            f"{arm:14} {t2['Ir']:13,d} {d1_2m:11,d} {t2['DLmr']:9,d} {t2['DLmw']:10,d} "
            f"{t16['DLmr']:9,d} {t16['DLmw']:10,d} {cliff_mw:10,d} {d2m_mb:+9.1f}"
        )
        summary[arm] = {
            "2m": t2,
            "16m": t16,
            "cliff_dlmw": cliff_mw,
            "cliff_dlmr": cliff_mr,
            "cliff_mb_x4": round((cliff_mw + cliff_mr) * B_X4, 2),
            "d2m_vs_stock_lines": d2m_tot,
            "d2m_vs_stock_mb_x4": round(d2m_mb, 2),
            "dIr_vs_stock": t2["Ir"] - stock_2m["Ir"],
        }
        if (arm, "256k") in loaded:
            summary[arm]["256k"] = loaded[(arm, "256k")]["__TOTAL__"]

    # Show top function diffs at 2M vs stock for each arm present
    fn_diffs = {}
    for cmp_arm in ("a2", "b2v9", "lb64", "a2-b2v9", "a2-lb64", "host-a2-b2v9"):
        if (cmp_arm, "2m") not in loaded:
            continue
        base_f = loaded[("b2v9" if cmp_arm == "lb64" and ("b2v9", "2m") in loaded else "stock", "2m")]
        if cmp_arm == "host-a2-b2v9" and ("a2-b2v9", "2m") in loaded:
            base_f = loaded[("a2-b2v9", "2m")]
            label = "host-a2-b2v9 - a2-b2v9"
        elif cmp_arm == "lb64":
            label = "lb64 - b2v9"
        elif cmp_arm == "a2-lb64" and ("a2-b2v9", "2m") in loaded:
            base_f = loaded[("a2-b2v9", "2m")]
            label = "a2-lb64 - a2-b2v9"
        else:
            label = f"{cmp_arm} - stock"
        cur_f = loaded[(cmp_arm, "2m")]
        rows = []
        for fn in set(base_f) | set(cur_f):
            if fn == "__TOTAL__":
                continue
            a, b = base_f.get(fn, {}), cur_f.get(fn, {})
            d_dl = (b.get("DLmr", 0) + b.get("DLmw", 0)) - (a.get("DLmr", 0) + a.get("DLmw", 0))
            d_ir = b.get("Ir", 0) - a.get("Ir", 0)
            if abs(d_dl) > 15_000:
                rows.append((d_dl, b.get("DLmr", 0) - a.get("DLmr", 0), b.get("DLmw", 0) - a.get("DLmw", 0), d_ir, fn))
        rows.sort(key=lambda r: -abs(r[0]))
        print(f"\n--- Top 2M DL diffs: {label} ---")
        for d_dl, d_mr, d_mw, d_ir, fn in rows[:10]:
            print(f"  {d_dl:+10,d} (R{d_mr:+8,d} W{d_mw:+9,d}) dIr={d_ir:+11,d}  {fn[:72]}")
        fn_diffs[label] = [
            {"dDL": r[0], "dDLmr": r[1], "dDLmw": r[2], "dIr": r[3], "fn": r[4]} for r in rows[:15]
        ]

    # Compare 256K vs 2M for lb64 - b2v9 (direct verification of C1)
    if ("b2v9", "256k") in loaded and ("lb64", "256k") in loaded:
        print("\n--- C1 Verification: lb64 - b2v9 across LL sizes ---")
        for sz in ("256k", "2m", "16m"):
            a = loaded[("b2v9", sz)]["__TOTAL__"]
            b = loaded[("lb64", sz)]["__TOTAL__"]
            print(
                f"  {sz:4}: dIr={b['Ir']-a['Ir']:+12,d} dD1={b['D1mr']+b['D1mw']-a['D1mr']-a['D1mw']:+10,d} "
                f"dDLmr={b['DLmr']-a['DLmr']:+9,d} dDLmw={b['DLmw']-a['DLmw']:+9,d} "
                f"dDL={b['DLmr']+b['DLmw']-a['DLmr']-a['DLmw']:+10,d} ({(b['DLmr']+b['DLmw']-a['DLmr']-a['DLmw'])*B_X4:+.1f} MB x4)"
            )

    if len(sys.argv) > 1 and "--json" in sys.argv:
        out_path = Path(__file__).resolve().parent / "results/cachegrind_matrix.json"
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps({"summary": summary, "fn_diffs": fn_diffs}, indent=2) + "\n")
        print(f"\nWrote {out_path}")


if __name__ == "__main__":
    main()
