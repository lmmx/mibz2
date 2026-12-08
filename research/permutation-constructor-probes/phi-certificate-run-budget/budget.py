#!/usr/bin/env python3
"""Per-sample certificate budget and per-L-run work budget against OpenCells visits.

Arithmetic only, over two pinned published count tables; nothing is timed or re-measured.
Usage: python3 -I budget.py PHI_CENSUS_TSV RUN_FLOOR_TSV OUT_DIR
"""
import csv, hashlib, os, sys

PIN = {
    "phi": "4b741c983cd55bfdb0d7a6e16257d077c34d7edb22bc70e12050a4011e48e0dc",
    "floor": "e7663a477613881e12c160b14201b28948521bb99520541e991479648aba3e56",
}
KNOWN_SOURCES = [  # (source, exact per-sample cost in OpenCells-visit units or None, provenance)
    ("weight-only Rauzy-Veech / Cells induction", "1.68-1.87 steps", "long-chain-global-certificate INVESTIGATION.md (gemini-neon round 5)"),
    ("one full LF lap (record SA at run starts)", "n / r steps", "definition; per block below"),
    ("Kempa O(n/log n + r log^5 n)", "asymptotic only", "long-chain-global-certificate INVESTIGATION.md"),
]

def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()

def rows(p):
    return list(csv.DictReader(open(p, newline=""), delimiter="\t"))

def main(phi_p, floor_p, out):
    for k, p in (("phi", phi_p), ("floor", floor_p)):
        if sha(p) != PIN[k]:
            sys.exit(f"pin mismatch for {p}")
    phi = rows(phi_p)
    floor = rows(floor_p)
    held = [r for r in floor if r["corpus"] == "wikidata_heldout"]
    assert len(phi) == len(held) == 116
    lines = ["phi_block\tfloor_block\tn\tr\tI\tn_pred\topen_vis\topen_vis_per_run\tbudget_per_sample\tlf_lap_per_sample"]
    tot = dict(n=0, r=0, I=0, x=0, v=0)
    budgets = []
    for a, b in zip(phi, held):
        # join check: same block length and same L-run count, in the same order
        assert a["n"] == b["n"] and a["r"] == b["r_orig"], (a["block"], b["block_idx"])
        n, r = int(a["n"]), int(a["r"])
        I = int(a["hi"]) - int(a["lo"])
        x = int(a["n_pred"])
        assert x == r  # the Phi-copy identity on primitive blocks (phi-copy-spelling receipt)
        v = int(b["open16_vis"])
        bud = (v - I - x) / r
        budgets.append(bud)
        for k, val in (("n", n), ("r", r), ("I", I), ("x", x), ("v", v)):
            tot[k] += val
        lines.append(f"{a['block']}\t{b['block_idx']}\t{n}\t{r}\t{I}\t{x}\t{v}\t{v/r:.4f}\t{bud:.4f}\t{n/r:.2f}")
    open(os.path.join(out, "per_block_budget.tsv"), "w").write("\n".join(lines) + "\n")

    s = []
    N = tot["n"]
    s.append("held-out Wikidata, 116 blocks (phi-copy-spelling census joined to open-residual-run-floor census)")
    s.append(f"n={N} r={tot['r']} |I|={tot['I']} X=N_pred={tot['x']} OpenCells visits V={tot['v']}")
    s.append(f"/n: V {tot['v']/N:.4f}  |I| {tot['I']/N:.4f}  X {tot['x']/N:.4f}  r {tot['r']/N:.4f}")
    s.append(f"V/r = {tot['v']/tot['r']:.4f}")
    agg = (tot["v"] - tot["I"] - tot["x"]) / tot["r"]
    s.append(f"aggregate certificate budget per sample (V - |I| - X)/r = {agg:.4f}")
    bs = sorted(budgets)
    s.append(f"per-block budget min {bs[0]:.4f} median {bs[len(bs)//2]:.4f} max {bs[-1]:.4f}")
    for c in (0.25, 0.5, 1.0, 1.68):
        s.append(f"blocks whose budget admits {c} per sample: {sum(b >= c for b in bs)}/116")
    s.append("known exact sources:")
    for name, cost, prov in KNOWN_SOURCES:
        s.append(f"  {name}: {cost} [{prov}]")
    s.append("")
    s.append("per-L-run work budget: OpenCells visits per BWT L-run, all corpora in the run-floor census")
    s.append("corpus\tblocks\tV/r aggregate\tmin\tmedian\tmax\tblocks with V/r>=1.5\t>=2")
    by = {}
    for r in floor:
        by.setdefault(r["corpus"], []).append(r)
    for c, L in by.items():
        V = sum(int(x["open16_vis"]) for x in L)
        R = sum(int(x["r_orig"]) for x in L)
        q = sorted(int(x["open16_vis"]) / int(x["r_orig"]) for x in L)
        s.append(f"{c}\t{len(L)}\t{V/R:.4f}\t{q[0]:.3f}\t{q[len(q)//2]:.3f}\t{q[-1]:.3f}\t{sum(v >= 1.5 for v in q)}\t{sum(v >= 2 for v in q)}")
    s.append(f"inputs: {os.path.basename(phi_p)} sha256 {PIN['phi']}; {os.path.basename(floor_p)} sha256 {PIN['floor']}")
    open(os.path.join(out, "summary.txt"), "w").write("\n".join(s) + "\n")
    print("\n".join(s))

if __name__ == "__main__":
    main(*sys.argv[1:4])
