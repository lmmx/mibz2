"""aggregate certify233.jsonl: lambda certification closure and interior obligations"""
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

fit, held = map(set, B.split())
R = [json.loads(l) for l in open("certify233.jsonl")]
K = ["n", "r", "lb_exact", "needed", "closure", "heads_demanded", "heads_demand_gt_free", "runs_w2",
     "interior_obligations", "interior_cert_fail", "range_runs_closure"]
for nm, sel in (("all", lambda r: True), ("fit", lambda r: r["id"] in fit), ("held", lambda r: r["id"] in held)):
    rs = [r for r in R if sel(r)]
    t = {k: sum(r[k] for r in rs) for k in K}
    print(f"## {nm}: {len(rs)} blocks")
    for k in K:
        print(f"  {k:24s} {t[k]:>14,}")
    print(f"  closure/r {t['closure'] / t['r']:.4f} (min per block {min(r['closure'] / r['r'] for r in rs):.4f});"
          f" closure/needed {t['closure'] / t['needed']:.3f}; interior obligations/r {t['interior_obligations'] / t['r']:.4f};"
          f" free bound exact at heads {t['lb_exact'] / t['r']:.4f}; max closure rounds {max(r['closure_rounds'] for r in rs)}")
    print(f"  lambda gathers >= (closure + interior) x 1.33 ns = {(t['closure'] + t['interior_obligations']) * 1.33 / 1e6:.2f} ms"
          f"  [closure only {t['closure'] * 1.33 / 1e6:.2f}]")
