"""Oracle-optimal ruler choice under R-level translation dedup (upper bound for ANY ruler set S).

Per strand s (rulers exactly at chosen strand starts, first ruler at step 0), the decoder saves
lambda_s visits: per skipped visit chase 1.433 + per-visit spell 1.121 ns, plus 9.45 ns per skipped
long visit (spell_settle pf split, map/prices.md s3), and pays one ruler c_r and the skipped bytes once
more in the scratch->output pass (0.017 ns/B, word_copy_chunk32_byte 10T, i9p:4989). An oracle picks
exactly the strands with positive net. Output: per-block sums; agg at the end (fractions of m, x1 ms).
"""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import ors
import blocks as B

CV, CLONG, CB = 1.433 + 1.121, 9.45, 0.017
CRS = (10.0, 15.0, 20.0, 25.9, 29.5)
ids = [int(x) for x in sys.argv[1:]]
acc = dict(m=0, n=0)
for i in ids:
    b = B.load(i)
    P = ors.prep(b)
    m = P["m"]
    S = np.zeros(m, bool)
    S[np.flatnonzero(P["start"]) + 1] = True
    S[P["rank_of"][b.p]] = True
    lam, first, sv, sb, sl, slong = ors.strand_scan(P, S)
    assert (first == 0).all() and (sv == lam).all()
    gain = sv * CV + slong * CLONG - sb * CB          # ns per strand before its ruler
    rec = dict(id=i, m=m, n=b.n, strands=int(len(lam)), U=int(sv.sum()), gain_ns=float(gain.sum()))
    for cr in CRS:
        pos = gain > cr
        rec[f"cr{cr}"] = dict(sel=int(pos.sum()), U=int(sv[pos].sum()), net_ns=float((gain[pos] - cr).sum()))
    print(json.dumps(rec), flush=True)
    acc["m"] += m; acc["n"] += b.n
    for k, v in rec.items():
        if isinstance(v, dict):
            a = acc.setdefault(k, dict(sel=0, U=0, net_ns=0.0))
            for kk in v: a[kk] += v[kk]
        elif k not in ("id", "m", "n"):
            acc[k] = acc.get(k, 0) + v
M1 = 26_567_581
print("AGG", json.dumps(acc))
for cr in CRS:
    a = acc[f"cr{cr}"]
    print(f"c_r {cr:5.1f} ns: oracle selects {a['sel']/acc['m']:.4f} m strands, U {a['U']/acc['m']:.3f} m, "
          f"net saving {a['net_ns']/acc['m']:.3f} ns/visit = {a['net_ns']/acc['m']*M1/1e6:.2f} ms x1 (before per-step probe cost)")
