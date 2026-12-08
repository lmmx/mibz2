"""Summarise data/run.tsv under the frozen rule in registration.md."""
import csv, statistics, sys

R = 7
rows = list(csv.DictReader(open(sys.argv[1]), delimiter="\t"))
arms = ["mtf", "front", "mtf_scan"]

def med(r, a):
    return statistics.median(int(r[f"{a}_ns_{i}"]) for i in range(R))

def report(name, sel):
    if not sel:
        return
    n = sum(int(r["n"]) for r in sel)
    runs = sum(int(r["r"]) for r in sel)
    tot = {a: sum(med(r, a) for r in sel) for a in arms}
    rep = {a: [sum(int(r[f"{a}_ns_{i}"]) for r in sel) for i in range(R)] for a in arms}
    pf = [rep["front"][i] / rep["mtf"][i] for i in range(R)]
    ps = [rep["mtf_scan"][i] / rep["mtf"][i] for i in range(R)]
    spread = max(rep["mtf"]) / min(rep["mtf"])
    print(f"## {name}: {len(sel)} blocks, n={n:,}, r={runs:,} (n/r={n/runs:.2f})")
    for a in arms:
        print(f"  {a:9s} {tot[a]/1e6:9.2f} ms  {tot[a]/n:.4f} ns/row  {tot[a]/runs:.3f} ns/run")
    print(f"  front/mtf    {tot['front']/tot['mtf']:.4f}  per-repeat {min(pf):.4f}..{max(pf):.4f}")
    print(f"  mtf_scan/mtf {tot['mtf_scan']/tot['mtf']:.4f}  per-repeat {min(ps):.4f}..{max(ps):.4f}")
    print(f"  mtf per-repeat spread {spread:.4f} -> {'VALID' if spread <= 1.25 else 'VOID'}")
    print(f"  marginal post-hoc scan {(tot['mtf_scan']-tot['mtf'])/runs:.3f} ns/run, front-mtf {(tot['front']-tot['mtf'])/runs:.3f} ns/run")

bad = [r for r in rows if r["ok_bytes"] != "1" or r["ok_runs"] != "1"]
lit = [r for r in rows if r["ok_lit_identity"] != "1"]
print(f"blocks {len(rows)}; exactness failures {len(bad)}; literal+1==r exceptions {len(lit)}")
print(f"runs of length 1: {sum(int(r['runs_len1']) for r in rows):,} of {sum(int(r['r']) for r in rows):,}; records {sum(int(r['records']) for r in rows):,}")
report("all", rows)
report("takes_runs", [r for r in rows if r["takes_runs"] == "1"])
report("column route", [r for r in rows if r["takes_runs"] == "0"])
